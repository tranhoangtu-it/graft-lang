//! Canonical printer: the one and only text form of a tree. No options, so two
//! programs with the same tree always print byte-identical text.

use crate::ast::{category, Category, Kind, Node};

const INDENT: &str = "    ";

fn pad(out: &mut String, level: usize) {
    for _ in 0..level {
        out.push_str(INDENT);
    }
}

fn comment_lines(out: &mut String, comments: &[String], level: usize) {
    for c in comments {
        pad(out, level);
        if c.is_empty() {
            out.push_str("//\n");
        } else {
            out.push_str("// ");
            out.push_str(c);
            out.push('\n');
        }
    }
}

/// Prints a whole file: functions separated by one blank line.
pub fn print_file(items: &[Node], end_comments: &[String]) -> String {
    print_items(items.iter(), end_comments)
}

/// Like `print_file`, for functions that are not stored side by side.
pub fn print_items<'a>(items: impl Iterator<Item = &'a Node>, end_comments: &[String]) -> String {
    let mut out = String::new();
    let mut any = false;
    for it in items {
        if any {
            out.push('\n');
        }
        any = true;
        item(&mut out, it);
    }
    if !end_comments.is_empty() {
        if any {
            out.push('\n');
        }
        comment_lines(&mut out, end_comments, 0);
    }
    out
}

/// Prints one node as a snippet (no trailing newline) that `parse_snippet`
/// accepts for the node's category. Used to build patch text.
pub fn print_snippet(n: &Node) -> String {
    let mut out = String::new();
    match category(n.kind) {
        Some(Category::Item) => item(&mut out, n),
        Some(Category::Stmt) => stmt(&mut out, n, 0),
        Some(Category::Block) => block(&mut out, n, 0),
        Some(Category::Expr) => expr(&mut out, n, 0),
        Some(Category::Type) => out.push_str(&n.val),
        Some(Category::Param) => param(&mut out, n),
        Some(Category::Effects) => effects_clause(&mut out, n),
        None => {}
    }
    out.trim_end_matches('\n').to_string()
}

fn param(out: &mut String, p: &Node) {
    out.push_str(&p.val);
    out.push_str(": ");
    if let Some(t) = p.kids.first() {
        out.push_str(&t.val);
    }
}

fn effects_clause(out: &mut String, e: &Node) {
    if e.kids.is_empty() {
        return;
    }
    out.push_str("uses ");
    let names: Vec<&str> = e.kids.iter().map(|k| k.val.as_str()).collect();
    out.push_str(&names.join(", "));
}

fn item(out: &mut String, n: &Node) {
    match n.kind {
        Kind::Struct => struct_item(out, n),
        _ => fn_item(out, n),
    }
}

/// One field per line, each followed by a comma.
fn struct_item(out: &mut String, s: &Node) {
    comment_lines(out, &s.comments, 0);
    out.push_str("struct ");
    out.push_str(&s.val);
    if s.kids.is_empty() && s.end_comments.is_empty() {
        out.push_str(" {}\n");
        return;
    }
    out.push_str(" {\n");
    for f in &s.kids {
        comment_lines(out, &f.comments, 1);
        pad(out, 1);
        param(out, f);
        out.push_str(",\n");
    }
    comment_lines(out, &s.end_comments, 1);
    out.push_str("}\n");
}

fn fn_item(out: &mut String, f: &Node) {
    comment_lines(out, &f.comments, 0);
    out.push_str("fn ");
    out.push_str(&f.val);
    out.push('(');
    for (i, p) in f.kids[0].kids.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        param(out, p);
    }
    out.push(')');
    if f.kids[1].val != "unit" {
        out.push_str(" -> ");
        out.push_str(&f.kids[1].val);
    }
    if !f.kids[2].kids.is_empty() {
        out.push(' ');
        effects_clause(out, &f.kids[2]);
    }
    out.push(' ');
    block(out, &f.kids[3], 0);
    out.push('\n');
}

fn block(out: &mut String, b: &Node, level: usize) {
    if b.kids.is_empty() && b.end_comments.is_empty() {
        out.push_str("{}");
        return;
    }
    out.push_str("{\n");
    for s in &b.kids {
        stmt(out, s, level + 1);
    }
    comment_lines(out, &b.end_comments, level + 1);
    pad(out, level);
    out.push('}');
}

fn stmt(out: &mut String, s: &Node, level: usize) {
    comment_lines(out, &s.comments, level);
    pad(out, level);
    match s.kind {
        Kind::Let | Kind::LetMut => {
            out.push_str(if s.kind == Kind::LetMut {
                "let mut "
            } else {
                "let "
            });
            out.push_str(&s.val);
            if s.kids[0].val != "_" {
                out.push_str(": ");
                out.push_str(&s.kids[0].val);
            }
            out.push_str(" = ");
            expr(out, &s.kids[1], 0);
            out.push(';');
        }
        Kind::Assign => {
            out.push_str(&s.val);
            out.push_str(" = ");
            expr(out, &s.kids[0], 0);
            out.push(';');
        }
        Kind::If => if_chain(out, s, level),
        Kind::While => {
            out.push_str("while ");
            expr(out, &s.kids[0], 0);
            out.push(' ');
            block(out, &s.kids[1], level);
        }
        Kind::Return => {
            out.push_str("return");
            if let Some(v) = s.kids.first() {
                out.push(' ');
                expr(out, v, 0);
            }
            out.push(';');
        }
        Kind::AssignIndex => {
            out.push_str(&s.val);
            out.push('[');
            expr(out, &s.kids[0], 0);
            out.push_str("] = ");
            expr(out, &s.kids[1], 0);
            out.push(';');
        }
        Kind::ExprStmt => {
            expr(out, &s.kids[0], 0);
            out.push(';');
        }
        _ => {}
    }
    out.push('\n');
}

fn if_chain(out: &mut String, n: &Node, level: usize) {
    out.push_str("if ");
    expr(out, &n.kids[0], 0);
    out.push(' ');
    block(out, &n.kids[1], level);
    if let Some(e) = n.kids.get(2) {
        out.push_str(" else ");
        if e.kind == Kind::If {
            if_chain(out, e, level);
        } else {
            block(out, e, level);
        }
    }
}

fn prec(n: &Node) -> u8 {
    match n.kind {
        Kind::Binary => match n.val.as_str() {
            "||" => 1,
            "&&" => 2,
            "==" | "!=" => 3,
            "<" | "<=" | ">" | ">=" => 4,
            "+" | "-" => 5,
            _ => 6,
        },
        Kind::Unary | Kind::Ref => 7,
        _ => 8,
    }
}

/// A string literal in its one canonical spelling: escapes for the characters
/// the lexer cannot take raw, everything else as is.
fn quote(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\0' => out.push_str("\\0"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Prints an expression, adding parentheses only where the tree needs them
/// (all binary operators are left-associative).
fn expr(out: &mut String, n: &Node, min: u8) {
    let p = prec(n);
    let paren = p < min;
    if paren {
        out.push('(');
    }
    match n.kind {
        Kind::Int | Kind::Bool | Kind::Var => out.push_str(&n.val),
        Kind::Call => {
            out.push_str(&n.val);
            out.push('(');
            for (i, a) in n.kids.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                expr(out, a, 0);
            }
            out.push(')');
        }
        Kind::Unary => {
            out.push_str(&n.val);
            expr(out, &n.kids[0], 7);
        }
        Kind::Str => quote(out, &n.val),
        Kind::Index => {
            out.push_str(&n.val);
            out.push('[');
            expr(out, &n.kids[0], 0);
            out.push(']');
        }
        Kind::ArrayLit => {
            out.push('[');
            for (i, e) in n.kids.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                expr(out, e, 0);
            }
            out.push(']');
        }
        Kind::ArrayRepeat => {
            out.push('[');
            expr(out, &n.kids[0], 0);
            out.push_str("; ");
            out.push_str(&n.kids[1].val);
            out.push(']');
        }
        Kind::Ref => {
            out.push_str(&n.val);
            if n.val != "&" {
                out.push(' ');
            }
            out.push_str(&n.kids[0].val);
        }
        Kind::StructLit => {
            out.push_str(&n.val);
            out.push_str(" { ");
            for (i, f) in n.kids.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&f.val);
                out.push_str(": ");
                expr(out, &f.kids[0], 0);
            }
            out.push_str(" }");
        }
        Kind::Binary => {
            expr(out, &n.kids[0], p);
            out.push(' ');
            out.push_str(&n.val);
            out.push(' ');
            expr(out, &n.kids[1], p + 1);
        }
        _ => {}
    }
    if paren {
        out.push(')');
    }
}
