//! Diagnostics as data: stable code, exact span, node path, machine-applicable fix.

use crate::json::escape;
use crate::patch::PatchOp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Debug)]
pub struct Fix {
    pub description: String,
    /// Whether it can only be what was meant. A guess is offered, and it is for the reader
    /// to say whether it is right.
    pub sure: bool,
    pub patch: Vec<PatchOp>,
}

impl Fix {
    pub fn new(description: impl Into<String>, op: PatchOp) -> Fix {
        Fix {
            description: description.into(),
            sure: true,
            patch: vec![op],
        }
    }

    /// The same fix as something that may have been meant.
    pub fn guess(self) -> Fix {
        Fix {
            sure: false,
            ..self
        }
    }
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub code: String,
    pub message: String,
    pub file: String,
    pub start: Pos,
    pub end: Pos,
    /// Path of the offending node (see `graft tree`); empty when there is no node.
    pub node: String,
    pub fix: Option<Fix>,
}

/// 1-based line and column (counted in characters) of a byte offset.
pub fn line_col(src: &str, off: usize) -> Pos {
    let off = off.min(src.len());
    let mut line = 1;
    let mut col = 1;
    for (i, ch) in src.char_indices() {
        if i >= off {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    Pos { line, col }
}

/// Characters of a message that are shown. A name or a number in the source can be of any
/// length, and who reads this may pay for every character.
const MAX_MESSAGE: usize = 1000;

/// Longest text of a fix that is shown to a reader.
const MAX_FIX: usize = 100;

/// A message without its middle, if it is too long.
pub(crate) fn shortened(message: &str) -> String {
    let count = message.chars().count();
    if count <= MAX_MESSAGE {
        return message.to_string();
    }
    let head: String = message.chars().take(MAX_MESSAGE / 2).collect();
    let tail: String = message.chars().skip(count - MAX_MESSAGE / 4).collect();
    let left_out = count - MAX_MESSAGE / 2 - MAX_MESSAGE / 4;
    format!("{head} [.. {left_out} characters ..] {tail}")
}

impl Diagnostic {
    /// The same diagnostic of an item that shares its `name` with one before it. The name
    /// stands for the first of them, so its paths start with its position instead.
    pub(crate) fn by_position(mut self, name: &str, at: usize) -> Diagnostic {
        let renamed = |path: &str| {
            let rest = path.strip_prefix(name)?;
            (rest.is_empty() || rest.starts_with('/')).then(|| format!("#{at}{rest}"))
        };
        if let Some(path) = renamed(&self.node) {
            self.node = path;
        }
        for op in self.fix.iter_mut().flat_map(|f| &mut f.patch) {
            if let Some(path) = renamed(&op.at) {
                op.at = path;
            }
        }
        self
    }

    pub fn to_json(&self) -> String {
        let mut s = format!(
            "{{\"code\":{},\"severity\":\"error\",\"message\":{},\"file\":{},\
             \"span\":{{\"start\":{{\"line\":{},\"col\":{}}},\"end\":{{\"line\":{},\"col\":{}}}}},\"node\":{}",
            escape(&self.code),
            escape(&shortened(&self.message)),
            escape(&self.file),
            self.start.line,
            self.start.col,
            self.end.line,
            self.end.col,
            escape(&self.node)
        );
        if let Some(fix) = &self.fix {
            let ops: Vec<String> = fix.patch.iter().map(PatchOp::to_json).collect();
            s.push_str(&format!(
                ",\"fix\":{{\"description\":{},\"sure\":{},\"patch\":[{}]}}",
                escape(&fix.description),
                fix.sure,
                ops.join(",")
            ));
        }
        s.push('}');
        s
    }

    pub fn to_human(&self) -> String {
        let mut s = format!(
            "error[{}]: {}\n  --> {}:{}:{}",
            self.code,
            shortened(&self.message),
            self.file,
            self.start.line,
            self.start.col
        );
        if let Some(fix) = &self.fix {
            let how = if fix.sure { "fix" } else { "maybe" };
            s.push_str(&format!("\n  {how}: {}", fix.description));
            // What to write instead, unless that is what it says already.
            let new = match fix.patch.as_slice() {
                [op] => op.with.as_deref().unwrap_or_default(),
                _ => "",
            };
            let is_short = !new.contains('\n') && (1..=MAX_FIX).contains(&new.chars().count());
            if is_short && !fix.description.contains(&format!("`{new}`")) {
                s.push_str(&format!(": {new}"));
            }
        }
        s
    }
}

pub fn report_json(diags: &[Diagnostic]) -> String {
    let items: Vec<String> = diags.iter().map(Diagnostic::to_json).collect();
    format!(
        "{{\"ok\":{},\"errors\":{},\"diagnostics\":[{}]}}",
        diags.is_empty(),
        diags.len(),
        items.join(",")
    )
}

pub fn report_human(diags: &[Diagnostic]) -> String {
    if diags.is_empty() {
        return "ok: no errors".to_string();
    }
    let parts: Vec<String> = diags.iter().map(Diagnostic::to_human).collect();
    parts.join("\n")
}
