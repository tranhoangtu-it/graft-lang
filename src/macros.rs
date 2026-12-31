//! `macro_rules!` of a program in Rust. Graft has no macros: what a call stands for is written
//! out before the text is parsed, and everything after that sees an ordinary program. Beside the
//! new text goes a map back to the one that was written, for all that tells a person where
//! something is.
//!
//! `stringify!`, `concat!`, `line!`, `file!` and `column!` are written out here too.

mod calls;
mod extent;
mod names;
mod rules;
mod text;
mod tokens;

use std::rc::Rc;

use crate::ast::Node;
use crate::diag::{line_col, Pos};
use crate::lexer::SyntaxError;
use crate::project::SourceFile;

use calls::Writer;
use rules::Macro;

/// A part of the new text: where it starts there, and where it comes from.
#[derive(Debug)]
struct Piece {
    out: u32,
    from: Origin,
}

#[derive(Clone, Copy, Debug)]
enum Origin {
    /// It stands in the file as it is, from this offset on.
    There(u32),
    /// A macro says it: that of the call with this number.
    Call(u32),
}

/// A call in the file, from the first character of its name to its last bracket.
#[derive(Debug)]
struct Call {
    start: u32,
    end: u32,
    name: String,
}

/// The file whose macros were written out, and which part of the new text is which of it.
#[derive(Debug)]
pub struct Written {
    /// The text as it is in the file.
    pub source: String,
    pieces: Vec<Piece>,
    calls: Vec<Call>,
    /// The macros that were written out, in the order of their first calls.
    pub names: Vec<String>,
}

impl Written {
    fn piece(&self, at: u32) -> Option<&Piece> {
        let after = self.pieces.partition_point(|p| p.out <= at);
        self.pieces.get(after.checked_sub(1)?)
    }

    fn call_around(&self, at: u32) -> Option<&Call> {
        let call = self.calls.partition_point(|c| c.start <= at).checked_sub(1);
        self.calls.get(call?).filter(|c| at < c.end)
    }

    /// Where in the file a part of the new text comes from, and the macro if one says it.
    fn origin(&self, start: u32, end: u32) -> (u32, u32, Option<&str>) {
        let (Some(first), Some(last)) = (self.piece(start), self.piece(end.max(start + 1) - 1))
        else {
            return (start, end, None);
        };
        let from = match first.from {
            Origin::There(at) => at + (start - first.out),
            Origin::Call(k) => self.calls[k as usize].start,
        };
        let to = match last.from {
            Origin::There(at) => at + (end.max(start) - last.out),
            Origin::Call(k) => self.calls[k as usize].end,
        };
        let call = self.call_around(from);
        match call.filter(|c| to <= c.end) {
            Some(call) if from > to => (call.start, call.end, Some(&call.name)),
            Some(call) => (from, to, Some(&call.name)),
            None => (from, to.max(from), None),
        }
    }

    /// The line in the file of a place in the new text, from 1.
    fn line_of(&self, ends: &[u32], at: u32) -> u32 {
        let from = self.origin(at, at + 1).0;
        ends.partition_point(|end| *end < from) as u32 + 1
    }

    /// Notes in every node the line of the file it comes from.
    pub(crate) fn number_lines(&self, items: &[Node]) {
        fn visit(n: &Node, line: &impl Fn(u32) -> u32) {
            n.line.set(line(n.span.start));
            n.kids.iter().for_each(|k| visit(k, line));
        }
        let ends: Vec<u32> = self
            .source
            .bytes()
            .enumerate()
            .filter(|(_, b)| *b == b'\n')
            .map(|(i, _)| i as u32)
            .collect();
        let line = |at| self.line_of(&ends, at);
        items.iter().for_each(|item| visit(item, &line));
    }

    /// Gives every node its place in the file, for one who works with the text as it is there.
    fn take_back(&self, items: &mut [Node]) {
        fn visit(n: &mut Node, map: &Written) {
            let (start, end, _) = map.origin(n.span.start, n.span.end);
            (n.span.start, n.span.end) = (start, end);
            n.kids.iter_mut().for_each(|k| visit(k, map));
        }
        items.iter_mut().for_each(|item| visit(item, self));
    }

    /// An error in the new text as one in the file.
    fn error(&self, e: SyntaxError) -> SyntaxError {
        let (start, end, name) = self.origin(e.start, e.end);
        SyntaxError {
            msg: match name {
                Some(name) => said_by(&e.msg, name),
                None => e.msg,
            },
            start,
            end,
            ..e
        }
    }
}

/// A message about what a macro stands for.
fn said_by(msg: &str, name: &str) -> String {
    format!("{msg}; this is in what `{name}!` stands for")
}

impl SourceFile {
    /// Where a part of the text is in the file, for a reader, and the message about it.
    pub(crate) fn place(&self, start: u32, end: u32, msg: String) -> (Pos, Pos, String) {
        let (text, (start, end, name)) = match &self.written {
            Some(map) => (&map.source, map.origin(start, end)),
            None => (&self.text, (start, end, None)),
        };
        let at = |offset: u32| line_col(text, offset as usize);
        let msg = match name {
            Some(name) => said_by(&msg, name),
            None => msg,
        };
        (at(start), at(end), msg)
    }
}

/// What a person is told once when files are written whose macros are written out.
pub fn note<'f>(files: impl Iterator<Item = &'f SourceFile>) -> Option<String> {
    const SHOWN: usize = 4;
    let mut names: Vec<&str> = Vec::new();
    for name in files
        .filter_map(|f| f.written.as_ref())
        .flat_map(|w| &w.names)
    {
        if !names.contains(&name.as_str()) {
            names.push(name);
        }
    }
    let shown: Vec<String> = names
        .iter()
        .take(SHOWN)
        .map(|n| format!("`{n}!`"))
        .collect();
    let more = match names.len().saturating_sub(SHOWN) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    (!shown.is_empty()).then(|| {
        format!(
            "Graft has no macros of its own, so what {}{more} stood for is written out in their place",
            shown.join(", ")
        )
    })
}

/// Whether a text can have anything to write out: a look at every `!` in it.
fn may_have(src: &str) -> bool {
    const NAMES: [&str; 6] = [
        "macro_rules",
        "stringify",
        "concat",
        "line",
        "file",
        "column",
    ];
    src.match_indices('!').any(|(at, _)| {
        NAMES
            .iter()
            .any(|name| src[..at].trim_end().ends_with(name))
    })
}

/// The macros of a text. What is wrong with one is for its own file to say.
fn declared<'s>(src: &'s str) -> Vec<Rc<Macro<'s>>> {
    if !has_some(src) {
        return Vec::new();
    }
    let Some(tokens) = tokens::read(src) else {
        return Vec::new();
    };
    calls::definitions(&tokens).unwrap_or_default()
}

/// The text with its macros written out. None if there is nothing to write out, or if the text
/// has something that is no token of Rust, which the parser is to say.
fn written_out(
    src: &str,
    path: &str,
    others: &[Rc<Macro<'_>>],
) -> Result<Option<(String, Written)>, SyntaxError> {
    let Some(tokens) = tokens::read(src) else {
        return Ok(None);
    };
    Writer::new(src, path, others).run(&tokens)
}

/// The text without macros, and the way back, for one who parses a text by itself.
pub(crate) struct Alone {
    pub(crate) text: String,
    map: Written,
}

impl Alone {
    pub(crate) fn error(&self, e: SyntaxError) -> SyntaxError {
        self.map.error(e)
    }

    /// Gives the items their places in the file, and the lines. What is left says which parts
    /// of the file are calls.
    pub(crate) fn take_back(self, items: &mut [Node]) -> Box<Written> {
        self.map.number_lines(items);
        self.map.take_back(items);
        let whole = Piece {
            out: 0,
            from: Origin::There(0),
        };
        Box::new(Written {
            pieces: vec![whole],
            ..self.map
        })
    }
}

/// Writes out the macros of a text that is parsed by itself. Those of `others` are known in it.
pub(crate) fn alone(src: &str, others: &[&str]) -> Result<Option<Alone>, SyntaxError> {
    if others.is_empty() && !may_have(src) {
        return Ok(None);
    }
    let others: Vec<Rc<Macro>> = others.iter().flat_map(|text| declared(text)).collect();
    let made = written_out(src, "", &others)?;
    Ok(made.map(|(text, map)| Alone { text, map }))
}

/// Whether other files can call a macro of this one.
pub(crate) fn has_some(src: &str) -> bool {
    src.contains("macro_rules!")
}

/// Writes out the macros of the files of a project. A file with an error in them keeps its
/// text, and the error is what is said about it.
pub(crate) fn write_out(files: &mut [SourceFile]) -> Vec<Option<SyntaxError>> {
    let mut errors: Vec<Option<SyntaxError>> = files.iter().map(|_| None).collect();
    let texts: Vec<&str> = files.iter().map(|f| f.text.as_str()).collect();
    let is_shared = texts.len() > 1 && texts.iter().any(|t| has_some(t));
    if !is_shared && !texts.iter().any(|t| may_have(t)) {
        return errors;
    }
    let made: Vec<_> = {
        let all: Vec<(usize, Rc<Macro>)> = match is_shared {
            true => {
                let of = |k: usize| declared(texts[k]).into_iter().map(move |m| (k, m));
                (0..texts.len()).flat_map(of).collect()
            }
            false => Vec::new(),
        };
        let made = files.iter().enumerate().map(|(k, file)| {
            let others = all.iter().filter(|(of, _)| *of != k);
            let others: Vec<Rc<Macro>> = others.map(|(_, m)| m.clone()).collect();
            match others.is_empty() && !may_have(&file.text) {
                true => Ok(None),
                false => written_out(&file.text, &file.path, &others),
            }
        });
        made.collect()
    };
    for ((file, made), error) in files.iter_mut().zip(made).zip(&mut errors) {
        match made {
            Ok(None) => {}
            Ok(Some((text, map))) => {
                file.text = text;
                file.written = Some(Box::new(map));
            }
            Err(e) => *error = Some(e),
        }
    }
    errors
}
