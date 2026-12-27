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
    pub patch: Vec<PatchOp>,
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

impl Diagnostic {
    pub fn to_json(&self) -> String {
        let mut s = format!(
            "{{\"code\":{},\"severity\":\"error\",\"message\":{},\"file\":{},\
             \"span\":{{\"start\":{{\"line\":{},\"col\":{}}},\"end\":{{\"line\":{},\"col\":{}}}}},\"node\":{}",
            escape(&self.code),
            escape(&self.message),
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
                ",\"fix\":{{\"description\":{},\"patch\":[{}]}}",
                escape(&fix.description),
                ops.join(",")
            ));
        }
        s.push('}');
        s
    }

    pub fn to_human(&self) -> String {
        let mut s = format!(
            "error[{}]: {}\n  --> {}:{}:{}",
            self.code, self.message, self.file, self.start.line, self.start.col
        );
        if !self.node.is_empty() {
            s.push_str(&format!("  (node {})", self.node));
        }
        if let Some(fix) = &self.fix {
            s.push_str(&format!("\n  fix: {}", fix.description));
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
    let mut parts: Vec<String> = diags.iter().map(Diagnostic::to_human).collect();
    parts.push(format!("{} error(s)", diags.len()));
    parts.join("\n")
}
