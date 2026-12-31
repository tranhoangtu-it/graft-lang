//! Finds the calls of the program's macros in the tokens of a file and writes out what they
//! stand for, by where each stands: among items or statements, as a value or as a pattern.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::extent::{is_closed, last_statement};
use super::names::{keep_apart, variables, Around, Mark};
use super::rules::Macro;
use super::text::Text;
use super::tokens::{close_of, escaped, open_of, stringified, Frag, Tok, K};
use super::Written;
use crate::diag::line_col;
use crate::lexer::{lex_quoted, raw_text, SyntaxError};

/// How deep macros can call each other. Rust stops at 128.
const MAX_CALLS: usize = 200;

/// How many tokens all macros of a file can stand for.
const MAX_TOKENS: usize = 1 << 20;

/// The macros that every program has.
const IN_RUST: [&str; 35] = [
    "assert",
    "assert_eq",
    "assert_ne",
    "cfg",
    "column",
    "compile_error",
    "concat",
    "dbg",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "env",
    "eprint",
    "eprintln",
    "file",
    "format",
    "format_args",
    "include",
    "include_bytes",
    "include_str",
    "line",
    "matches",
    "module_path",
    "option_env",
    "panic",
    "print",
    "println",
    "stringify",
    "thread_local",
    "todo",
    "unimplemented",
    "unreachable",
    "vec",
    "write",
    "writeln",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    Items,
    Statements,
    /// The arms of a `match`.
    Arms,
    Value,
    Pattern,
}

/// What is known inside of one pair of brackets.
struct Level {
    place: Place,
    /// Where the current item or statement starts.
    head: usize,
    /// The `=>` of the current arm was there.
    is_past_arrow: bool,
    /// There was a `match` whose `{` is still to come.
    awaits_arms: bool,
    /// How many macros there were before it.
    macros: usize,
}

impl Level {
    fn new(place: Place, head: usize, macros: usize) -> Level {
        Level {
            place,
            head,
            is_past_arrow: false,
            awaits_arms: false,
            macros,
        }
    }
}

/// What happens to a part of the tokens.
enum Step<'s> {
    Keep(usize, usize),
    /// The definition of a macro.
    Gone(usize, usize),
    /// A call from one token to another, its name, and what it stands for.
    Made(usize, usize, String, Vec<Tok<'s>>),
}

/// What is wrong, where, and whether it was found on the way.
struct Fault {
    msg: String,
    code: &'static str,
    from: usize,
    to: usize,
}

/// A macro, and where it is defined.
#[derive(Clone)]
struct Defined<'s> {
    of: Rc<Macro<'s>>,
    /// Where the definition ends in the file, 0 if it is in another one.
    end: usize,
    is_of_file: bool,
}

/// Where the call of the file stands that is written out.
#[derive(Default)]
struct Site {
    from: usize,
    /// Where the item starts that it is in.
    item: usize,
    /// Where the let starts whose value it is a part of.
    after_let: Option<usize>,
}

pub(super) struct Writer<'a, 's> {
    src: &'s str,
    path: &'a str,
    /// The macros that can be seen, the last one of a name first.
    seen: Vec<Defined<'s>>,
    /// Every time that one was written out.
    marks: Vec<Mark<'s>>,
    /// All of the file, for one that is called by its path, and those of the other files.
    all: Vec<Rc<Macro<'s>>>,
    others: &'a [Rc<Macro<'s>>],
    words: HashMap<String, usize>,
    site: Site,
    /// The variables that calls made for the file so far, each with where the call is.
    given: Vec<(usize, String)>,
    /// How many tokens there are so far.
    count: usize,
    /// Where the call is in the file.
    at: usize,
    names: Vec<String>,
}

fn is_definition(t: &[Tok], i: usize) -> bool {
    t[i].is("macro_rules") && t.get(i + 1).is_some_and(|t| t.is("!"))
}

/// All macros that a file defines, those inside of others left out.
pub(super) fn definitions<'s>(t: &[Tok<'s>]) -> Result<Vec<Rc<Macro<'s>>>, (String, usize)> {
    let mut all = Vec::new();
    let mut i = 0;
    while i < t.len() {
        if is_definition(t, i) {
            let read = Macro::read(t, i).map_err(|msg| (msg, i))?;
            i = read.end;
            all.push(Rc::new(read));
        } else {
            i += 1;
        }
    }
    Ok(all)
}

fn next_seen<'t, 's>(t: &'t [Tok<'s>], from: usize) -> Option<&'t Tok<'s>> {
    t.get(from..)?.iter().find(|t| !t.is_hidden())
}

fn last_seen<'t, 's>(t: &'t [Tok<'s>], to: usize) -> Option<&'t Tok<'s>> {
    t[..to].iter().rev().find(|t| !t.is_hidden())
}

/// Where the attributes start that stand right before `at`.
fn attributes_before(t: &[Tok], at: usize) -> usize {
    let mut start = at;
    while start > 0 && t[start - 1].is("]") {
        match open_of(t, start - 1) {
            Some(open) if open > 0 && t[open - 1].is("#") => start = open - 1,
            _ => break,
        }
    }
    start
}

/// What the `{` at `at` opens, by the words of the item or statement it belongs to.
fn opened(t: &[Tok], head: usize, at: usize) -> Place {
    let mut i = head;
    while i < at {
        let tok = &t[i];
        if tok.is("#") {
            i = close_of(t, i + 1).map_or(at, |end| end + 1);
            continue;
        }
        if tok.is("(") {
            i = close_of(t, i).map_or(at, |end| end + 1);
            continue;
        }
        if tok.is_hidden() || matches!(&*tok.s, "pub" | "unsafe" | "default") {
            i += 1;
            continue;
        }
        let holds_items = matches!(&*tok.s, "impl" | "trait" | "mod" | "extern");
        return match holds_items && tok.is_word() {
            true if !t[head..at].iter().any(|t| t.is("fn")) => Place::Items,
            _ => Place::Statements,
        };
    }
    Place::Statements
}

impl<'a, 's> Writer<'a, 's> {
    pub(super) fn new(src: &'s str, path: &'a str, others: &'a [Rc<Macro<'s>>]) -> Self {
        Writer {
            src,
            path,
            seen: Vec::new(),
            all: Vec::new(),
            others,
            words: HashMap::new(),
            marks: Vec::new(),
            site: Site::default(),
            given: Vec::new(),
            count: 0,
            at: 0,
            names: Vec::new(),
        }
    }

    fn offset(&self, t: &[Tok], i: usize) -> usize {
        t.get(i)
            .and_then(|t| t.at)
            .map_or(self.src.len(), |at| at as usize)
    }

    fn end_of(&self, t: &[Tok], i: usize) -> usize {
        self.offset(t, i) + t.get(i).map_or(0, |t| t.s.len())
    }

    pub(super) fn run(mut self, t: &[Tok<'s>]) -> Result<Option<(String, Written)>, SyntaxError> {
        let error = |f: Fault, this: &Self| SyntaxError {
            code: f.code,
            msg: f.msg,
            start: this.offset(t, f.from) as u32,
            end: this.end_of(t, f.to.saturating_sub(1)) as u32,
        };
        self.all = definitions(t).map_err(|(msg, i)| {
            let fault = Fault {
                msg,
                code: "E0002",
                from: i,
                to: i + 3,
            };
            error(fault, &self)
        })?;
        for tok in t.iter().filter(|t| t.is_word()) {
            *self.words.entry(tok.s.to_string()).or_default() += 1;
        }
        let steps = self.walk(t, Place::Items, 0).map_err(|f| error(f, &self))?;
        if let [Step::Keep(..)] | [] = steps.as_slice() {
            return Ok(None);
        }
        let mut text = Text::new(self.src);
        let mut at = 0;
        for step in &steps {
            match step {
                Step::Keep(..) => {}
                Step::Gone(from, to) => {
                    text.keep(at, self.offset(t, *from));
                    text.without_comments_above();
                    at = self.end_of(t, to - 1);
                }
                Step::Made(from, to, name, made) => {
                    let start = self.offset(t, *from);
                    text.keep(at, start);
                    at = self.end_of(t, to - 1);
                    text.call(name, start, at);
                    text.made(made, last_seen(t, *from), next_seen(t, *to));
                }
            }
        }
        text.keep(at, self.src.len());
        let names = std::mem::take(&mut self.names);
        Ok(Some(text.end(names)))
    }

    /// Goes over some tokens that stand in `base`.
    fn walk(&mut self, t: &[Tok<'s>], base: Place, depth: usize) -> Result<Vec<Step<'s>>, Fault> {
        let mut levels = vec![Level::new(base, 0, self.seen.len())];
        let mut steps = Vec::new();
        let (mut kept, mut i) = (0, 0);
        while i < t.len() {
            let tok = &t[i];
            let Some(level) = levels.last_mut() else {
                break;
            };
            if is_definition(t, i) {
                let fault = |msg| Fault {
                    msg,
                    code: "E0002",
                    from: i,
                    to: i + 3,
                };
                let read = Rc::new(Macro::read(t, i).map_err(fault)?);
                let start = attributes_before(t, i).max(kept);
                steps.extend((kept < start).then_some(Step::Keep(kept, start)));
                steps.push(Step::Gone(start, read.end));
                (kept, i) = (read.end, read.end);
                level.head = i;
                self.seen.push(Defined {
                    end: if depth == 0 { read.end } else { self.site.from },
                    of: read,
                    is_of_file: true,
                });
                continue;
            }
            // `#[macro_use]` says which macros can be seen, and all can.
            if tok.is("#") && t.get(i + 2).is_some_and(|t| t.is("macro_use")) {
                if let Some(end) = close_of(t, i + 1) {
                    steps.extend((kept < i).then_some(Step::Keep(kept, i)));
                    steps.push(Step::Gone(i, end + 1));
                    (kept, i) = (end + 1, end + 1);
                    level.head = i;
                    continue;
                }
            }
            if tok.is("use") {
                if let Some(end) = self.imported(t, i) {
                    let start = match i > kept && t[i - 1].is("pub") {
                        true => i - 1,
                        false => self.past_visibility(t, i).max(kept),
                    };
                    let start = attributes_before(t, start).max(kept);
                    steps.extend((kept < start).then_some(Step::Keep(kept, start)));
                    steps.push(Step::Gone(start, end));
                    (kept, i) = (end, end);
                    level.head = i;
                    continue;
                }
            }
            let is_call = tok.is_word()
                && t.get(i + 1).is_some_and(|t| t.is("!"))
                && t.get(i + 2).is_some_and(|t| t.k == K::Open);
            if is_call {
                if let Some((from, to, name, made)) = self.called(t, i, &levels, depth)? {
                    let from = from.max(kept);
                    steps.extend((kept < from).then_some(Step::Keep(kept, from)));
                    steps.push(Step::Made(from, to, name, made));
                    (kept, i) = (to, to);
                    if let Some(level) = levels.last_mut() {
                        if t[to - 1].is(";") || t[to - 1].is("}") {
                            level.head = to;
                        }
                    }
                    continue;
                }
            }
            let Some(level) = levels.last_mut() else {
                break;
            };
            match tok.k {
                K::Open => {
                    let place = match tok.is("{") {
                        true if level.awaits_arms => Place::Arms,
                        true => opened(t, level.head, i),
                        false => Place::Value,
                    };
                    level.awaits_arms &= !tok.is("{");
                    let macros = self.seen.len();
                    levels.push(Level::new(place, i + 1, macros));
                }
                K::Close => {
                    if levels.len() > 1 {
                        let closed = levels.pop();
                        self.seen.truncate(closed.map_or(0, |l| l.macros));
                    }
                    if let Some(level) = levels.last_mut().filter(|_| tok.is("}")) {
                        let goes_on = next_seen(t, i + 1).is_some_and(|t| {
                            matches!(&*t.s, "else" | "." | "?" | ")" | ",") && t.k != K::Lit
                        });
                        if !goes_on {
                            level.head = i + 1;
                            level.is_past_arrow = false;
                        }
                    }
                }
                _ if tok.is(";") => level.head = i + 1,
                _ if tok.is("match") => level.awaits_arms = true,
                _ if tok.is("=>") => level.is_past_arrow = true,
                _ if tok.is(",") && level.place == Place::Arms => {
                    level.is_past_arrow = false;
                    level.head = i + 1;
                }
                _ => {}
            }
            i += 1;
        }
        steps.extend((kept < t.len()).then_some(Step::Keep(kept, t.len())));
        Ok(steps)
    }

    /// Where `pub(crate)` starts before the word at `i`.
    fn past_visibility(&self, t: &[Tok], i: usize) -> usize {
        if i > 0 && t[i - 1].is(")") {
            if let Some(open) = open_of(t, i - 1).filter(|open| *open > 0) {
                if t[open - 1].is("pub") {
                    return open - 1;
                }
            }
        }
        i
    }

    /// The end of a `use` that names nothing but macros of the program.
    fn imported(&self, t: &[Tok], at: usize) -> Option<usize> {
        let end = (at..t.len()).find(|&i| t[i].is(";"))?;
        let mut names = 0;
        for i in at + 1..end {
            let ends = matches!(&*t[i + 1].s, "," | ";" | "}" | "as");
            if t[i].is_word() && ends {
                let name = &*t[i].s;
                let mut all = self.all.iter().chain(self.others);
                if !all.any(|m| m.name == name) {
                    return None;
                }
                names += 1;
            }
        }
        (names > 0).then_some(end + 1)
    }

    fn find(&self, name: &str, by_path: bool) -> Result<Option<Defined<'s>>, String> {
        let is_it = |m: &&Rc<Macro>| m.name == name;
        if let Some(found) = self.seen.iter().rev().find(|m| m.of.name == name) {
            return Ok(Some(found.clone()));
        }
        let defined = |of: &Rc<Macro<'s>>, is_of_file: bool| Defined {
            of: of.clone(),
            end: if is_of_file { of.end } else { 0 },
            is_of_file,
        };
        // One of Rust is what it is where no other can be seen.
        if !by_path && IN_RUST.contains(&name) {
            return Ok(None);
        }
        if let Some(found) = self.all.iter().rev().find(is_it) {
            return Ok(Some(defined(found, true)));
        }
        let mut others = self.others.iter().filter(is_it);
        match (others.next(), others.next()) {
            (Some(_), Some(_)) => Err(format!(
                "several files have a macro `{name}!`; give one of them another name"
            )),
            (found, _) => Ok(found.map(|m| defined(m, false))),
        }
    }

    /// The call whose name is at `i`: its first token, the one behind it, the name, and what it
    /// stands for. None for a macro that is not one of the program.
    #[allow(clippy::type_complexity)]
    fn called(
        &mut self,
        t: &[Tok<'s>],
        i: usize,
        levels: &[Level],
        depth: usize,
    ) -> Result<Option<(usize, usize, String, Vec<Tok<'s>>)>, Fault> {
        let name = t[i].s.to_string();
        let mut from = i;
        while from >= 2 && t[from - 1].is("::") && t[from - 2].is_word() {
            from -= 2;
        }
        let Some(close) = close_of(t, i + 2) else {
            return Ok(None);
        };
        let fault = |(code, msg)| Fault {
            msg,
            code,
            from,
            to: close + 1,
        };
        let is_own = from == i || matches!(&*t[from].s, "crate" | "self" | "super");
        let is_of_rust = !is_own && matches!(&*t[from].s, "std" | "core" | "alloc");
        if !is_own && !is_of_rust {
            return Ok(None);
        }
        let found = match is_of_rust {
            true => None,
            false => self
                .find(&name, from < i)
                .map_err(|msg| fault(("E0002", msg)))?,
        };
        if depth == 0 {
            self.at = self.offset(t, from);
        }
        let args = &t[i + 3..close];
        let Some(found) = found else {
            let made = self.standard(&name, args, depth);
            let made = made.map_err(|msg| fault(("E0002", msg)))?;
            return Ok(made.map(|tok| (from, close + 1, name, vec![tok])));
        };
        let place = place_of(t, from, close, levels);
        if depth == 0 {
            self.site = site_of(t, from, levels);
            if !self.names.contains(&name) {
                self.names.push(name.clone());
            }
        }
        let mut made = self.written(found, args, place, depth).map_err(fault)?;
        if depth == 0 {
            without_empty(&mut made);
            let (site, given) = (&self.site, &self.given);
            let mut around = Around {
                marks: &self.marks,
                words: &mut self.words,
                is_open: place == Place::Statements,
                visible: &|defined| visible(t, site, given, defined),
            };
            keep_apart(&mut made, &mut around).map_err(|why| fault(("E0002", why)))?;
            // What a call declares for its caller is there for the calls behind it.
            if place == Place::Statements {
                let declared = variables(&made).into_iter();
                let declared = declared.filter(|(at, by_let, ends)| {
                    *by_let && *ends == made.len() && made[*at].mark == 0
                });
                self.given
                    .extend(declared.map(|(at, ..)| (from, made[at].s.to_string())));
            }
        }
        let has_semicolon = t.get(close + 1).is_some_and(|t| t.is(";"));
        let is_block = t[i + 2].is("{");
        let mut to = close + 1;
        match place {
            Place::Items => to += usize::from(has_semicolon),
            Place::Statements => {
                let is_last = next_seen(t, to).is_none_or(|t| t.is("}"));
                to += usize::from(has_semicolon);
                if has_semicolon || is_block && !is_last {
                    end_statement(&mut made);
                } else if !is_block {
                    // Rust reads one at the end of a block as a value.
                    let is_one = last_statement(&made) == Some(0);
                    if is_one && made.last().is_some_and(|t| t.is(";")) && !made[0].is("let") {
                        made.pop();
                    }
                }
            }
            Place::Value if !made.is_empty() => {
                made.insert(
                    0,
                    Tok {
                        glued: true,
                        ..Tok::made(K::In(Frag::Expr), "")
                    },
                );
                if let Some(last) = made.last_mut() {
                    last.glued = t[close].glued;
                    last.ends_line = t[close].ends_line;
                }
                made.push(Tok::made(K::Out, ""));
            }
            _ => {}
        }
        if matches!(place, Place::Items | Place::Statements) {
            if let Some(last) = made.last_mut() {
                last.glued = false;
                last.ends_line = t[to - 1].ends_line;
            }
        }
        Ok(Some((from, to, name, made)))
    }

    /// What a macro of the program stands for, with everything it calls.
    fn written(
        &mut self,
        found: Defined<'s>,
        args: &[Tok<'s>],
        place: Place,
        depth: usize,
    ) -> Result<Vec<Tok<'s>>, (&'static str, String)> {
        if depth >= MAX_CALLS {
            let msg = format!(
                "macros call each other more than {MAX_CALLS} deep here, the last one is `{}!`; Rust stops at 128",
                found.of.name
            );
            return Err(("E0006", msg));
        }
        let most = MAX_TOKENS.saturating_sub(self.count);
        let mark = self.marks.len() as u32 + 1;
        self.marks
            .extend(found.of.origins.iter().map(|within| Mark {
                of: found.of.clone(),
                within: *within,
                defined: found.end,
                is_of_file: found.is_of_file,
            }));
        let made = found.of.written(args, mark, most);
        let mut made = made.map_err(|msg| ("E0002", msg))?;
        self.count += made.len();
        if place == Place::Value && made.last().is_some_and(|t| t.is(";")) {
            made.pop();
        }
        self.finished(&made, place, depth + 1)
    }

    /// The same tokens with the macros in them written out.
    fn finished(
        &mut self,
        t: &[Tok<'s>],
        place: Place,
        depth: usize,
    ) -> Result<Vec<Tok<'s>>, (&'static str, String)> {
        let macros = self.seen.len();
        let steps = self.walk(t, place, depth).map_err(|f| (f.code, f.msg))?;
        // One that is defined among statements or items stays for what comes after the call.
        if !matches!(place, Place::Statements | Place::Items) {
            self.seen.truncate(macros);
        }
        let mut out = Vec::with_capacity(t.len());
        for step in steps {
            match step {
                Step::Keep(from, to) => out.extend_from_slice(&t[from..to]),
                Step::Gone(..) => {}
                Step::Made(_, _, _, made) => out.extend(made),
            }
        }
        Ok(out)
    }

    /// What one of the macros of Rust stands for that say something about the text.
    fn standard(
        &mut self,
        name: &str,
        args: &[Tok<'s>],
        depth: usize,
    ) -> Result<Option<Tok<'s>>, String> {
        // A brace is nothing but a brace in it, unless `println!` and the like read it.
        let text = |text: &str| {
            let text = escaped(text)
                .replacen('{', "\\{", 1)
                .replacen('}', "\\}", 1);
            Some(Tok::made(K::Lit, format!("\"{text}\"")))
        };
        Ok(match name {
            "stringify" => text(&stringified(args)),
            "concat" => {
                let args = self
                    .finished(args, Place::Value, depth + 1)
                    .map_err(|(_, msg)| msg)?;
                text(&joined(&args)?)
            }
            "line" | "column" if args.is_empty() => {
                let place = line_col(self.src, self.at);
                let number = if name == "line" {
                    place.line
                } else {
                    place.col
                };
                Some(Tok::made(K::Lit, format!("{number}u32")))
            }
            "file" if args.is_empty() => text(self.path),
            // Rust stops with this text, so it is what is said here.
            "compile_error" => match args {
                [lit] if lit.k == K::Lit => return Err(said(&lit.s)?),
                _ => None,
            },
            _ => None,
        })
    }
}

/// Where a call stands, from its first token to its last bracket.
fn place_of(t: &[Tok], from: usize, close: usize, levels: &[Level]) -> Place {
    let Some(level) = levels.last() else {
        return Place::Value;
    };
    let before = last_seen(t, from);
    let is_attribute = attributes_before(t, from) < from;
    let starts = match before {
        None => true,
        Some(t) => t.is(";") || t.is("{") || t.is("}") || is_attribute,
    };
    let next = next_seen(t, close + 1);
    match level.place {
        Place::Items if starts => Place::Items,
        Place::Pattern if before.is_none() => Place::Pattern,
        // Behind an `if` stands the condition of the arm.
        Place::Arms if !level.is_past_arrow && !t[level.head..from].iter().any(|t| t.is("if")) => {
            Place::Pattern
        }
        Place::Statements if starts => {
            let ends = match next {
                None => true,
                Some(next) if next.is(";") || next.is("}") => true,
                Some(next) => t[close].is("}") && !next.is(".") && !next.is("?"),
            };
            match ends {
                true => Place::Statements,
                false => Place::Value,
            }
        }
        _ => Place::Value,
    }
}

/// Leaves out the statements that are nothing but a `;`.
fn without_empty(t: &mut Vec<Tok>) {
    let mut is_after = false;
    t.retain(|tok| {
        let is_empty = is_after && tok.is(";");
        if !tok.is_hidden() {
            is_after = tok.is(";") || tok.is("{");
        }
        !is_empty
    });
}

/// Puts a `;` behind the last statement if it needs one.
fn end_statement(t: &mut Vec<Tok>) {
    let is_ended = match t.last() {
        None => true,
        Some(last) if last.is(";") => true,
        Some(last) => match last_statement(t) {
            Some(start) => is_closed(&t[start..]),
            None => last.is("}"),
        },
    };
    if !is_ended {
        if let Some(last) = t.last_mut() {
            last.glued = true;
        }
        t.push(Tok::made(K::Punct, ";"));
    }
}

fn site_of(t: &[Tok], from: usize, levels: &[Level]) -> Site {
    let items = levels.iter().rev().find(|l| l.place == Place::Items);
    let statement = levels.iter().rev().find(|l| l.place == Place::Statements);
    let head = statement.map(|l| l.head);
    Site {
        from,
        item: items.map_or(0, |l| l.head),
        after_let: head.filter(|head| t.get(*head).is_some_and(|t| t.is("let"))),
    }
}

/// The variables that can be seen at a call, and that got their names behind the definition of
/// the macro.
fn visible(t: &[Tok], site: &Site, given: &[(usize, String)], defined: usize) -> HashSet<String> {
    let start = match defined <= site.from {
        true => site.item.max(defined),
        false => site.item,
    };
    // The `let` whose value the call is a part of has not made its variables yet.
    let is_later = |at: usize, by_let: bool| by_let && site.after_let.is_some_and(|l| at >= l);
    let part = &t[start.min(site.from)..site.from];
    variables(part)
        .into_iter()
        .filter(|(at, by_let, ends)| *ends == part.len() && !is_later(start + at, *by_let))
        .map(|(at, ..)| part[at].s.to_string())
        .chain(
            given
                .iter()
                .filter(|(at, _)| *at >= start)
                .map(|(_, name)| name.clone()),
        )
        .collect()
}
/// The text of `concat!`.
fn joined(args: &[Tok]) -> Result<String, String> {
    let seen: Vec<&Tok> = args.iter().filter(|t| !t.is_hidden()).collect();
    let mut out = String::new();
    for one in seen.split(|t| t.is(",")) {
        match one {
            [] => {}
            [sign, number] if sign.is("-") && number.k == K::Lit => {
                out.push('-');
                out.push_str(&said(&number.s)?);
            }
            [lit] if lit.k == K::Lit => out.push_str(&said(&lit.s)?),
            [word] if word.is("true") || word.is("false") => out.push_str(&word.s),
            _ => return Err("`concat!` puts literals together, and this is none".to_string()),
        }
    }
    Ok(out)
}

/// What a literal says in a text.
fn said(lit: &str) -> Result<String, String> {
    if let Some((text, _)) = raw_text(lit) {
        return Ok(text);
    }
    if lit.starts_with(['"', '\'']) {
        return lex_quoted(lit, 0).map(|(text, _)| text).map_err(|e| e.msg);
    }
    let digits = lit.replace('_', "");
    let suffixes = [
        "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize",
        "f32", "f64",
    ];
    let is_plain = lit.starts_with(|c: char| c.is_ascii_digit()) && !digits.starts_with("0x");
    if !is_plain || digits.starts_with("0b") || digits.starts_with("0o") {
        return Err(format!(
            "`concat!` of `{lit}` is not read here; write its text"
        ));
    }
    let suffix = suffixes.iter().find(|s| digits.ends_with(**s));
    Ok(digits[..digits.len() - suffix.map_or(0, |s| s.len())].to_string())
}
