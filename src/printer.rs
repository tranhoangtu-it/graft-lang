//! Canonical printer: the one and only text form of a tree. No options, so two
//! programs with the same tree always print byte-identical text.

use crate::ast::{category, is_value, members, type_params, Category, Kind, Node};
use crate::defs::last_part;
use crate::parser::{binary_strength, UNARY};

const INDENT: &str = "    ";
/// Binding strength of `if` and `match`, below every operator, and of what cannot
/// be split.
const LOOSE: u8 = 0;
const TIGHT: u8 = UNARY + 1;

/// Writes the text, or only follows it to learn on which line every node starts.
struct Printer {
    out: String,
    line: u32,
    /// Note lines in the nodes and keep no text.
    numbering: bool,
}

/// Prints a whole file: items separated by one blank line.
pub fn print_file(items: &[Node], end_comments: &[String]) -> String {
    print_items(items.iter(), end_comments)
}

/// Like `print_file`, for items that are not stored side by side.
pub fn print_items<'a>(items: impl Iterator<Item = &'a Node>, end_comments: &[String]) -> String {
    let mut p = Printer::new(false);
    let mut any = false;
    for it in items {
        if any {
            p.newline();
        }
        any = true;
        p.item(it);
    }
    if !end_comments.is_empty() {
        if any {
            p.newline();
        }
        p.comments(end_comments, 0);
    }
    p.out
}

/// Prints one node as a snippet (no trailing newline) that `parse_snippet`
/// accepts for the node's category. Used to build patch text.
pub fn print_snippet(n: &Node) -> String {
    let mut p = Printer::new(false);
    match category(n.kind) {
        Some(Category::Item) => p.item(n),
        Some(Category::Stmt) => p.stmt(n, 0),
        Some(Category::Block) => p.block(n, 0),
        Some(Category::Expr) => p.expr(n, 0, 0),
        Some(Category::Type) => p.text(&n.val),
        Some(Category::Param) => p.param(n),
        Some(Category::Effects) => p.effects(n),
        Some(Category::Arm) => p.arm(n, 0),
        Some(Category::Variant) => p.variant(n),
        Some(Category::FieldInit) => p.field_init(n, 0),
        None => {}
    }
    p.out.trim_end_matches('\n').to_string()
}

/// Notes in every node the line it is on when the item is printed by itself,
/// from 1, and returns how many lines that text has.
pub fn number_lines(item: &Node) -> u32 {
    let mut p = Printer::new(true);
    p.item(item);
    p.line - 1
}

/// The text of a string literal in its one canonical spelling: escapes for the
/// characters the lexer cannot take raw, everything else as is.
fn quoted(text: &str, quote: char) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\0' => out.push_str("\\0"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// A block that is nothing but a value, or a jump out of it, fits on its line.
fn is_short(b: &Node, jumps: bool) -> bool {
    let [only] = b.kids.as_slice() else {
        return false;
    };
    let jump = matches!(only.kind, Kind::Return | Kind::Break | Kind::Continue);
    b.end_comments.is_empty() && only.comments.is_empty() && (is_value(only) || (jumps && jump))
}

/// Whether every branch of an `if` used as a value is short.
fn is_short_if(n: &Node) -> bool {
    n.kids[1..].iter().all(|b| match b.kind {
        Kind::If => is_short_if(b),
        _ => is_short(b, false),
    })
}

fn strength(n: &Node) -> u8 {
    match n.kind {
        Kind::Binary => binary_strength(&n.val),
        Kind::Unary | Kind::Ref => UNARY,
        Kind::If | Kind::Match => LOOSE,
        _ => TIGHT,
    }
}

impl Printer {
    fn new(numbering: bool) -> Printer {
        Printer {
            out: String::new(),
            line: 1,
            numbering,
        }
    }

    fn text(&mut self, s: &str) {
        if !self.numbering {
            self.out.push_str(s);
        }
    }

    fn newline(&mut self) {
        self.text("\n");
        self.line += 1;
    }

    fn pad(&mut self, level: usize) {
        for _ in 0..level {
            self.text(INDENT);
        }
    }

    /// Notes that `n` starts here.
    fn starts(&self, n: &Node) {
        if self.numbering {
            n.line.set(self.line);
        }
    }

    fn comments(&mut self, comments: &[String], level: usize) {
        for c in comments {
            self.pad(level);
            self.text("//");
            if !c.is_empty() {
                self.text(" ");
                self.text(c);
            }
            self.newline();
        }
    }

    fn separated(&mut self, nodes: &[Node], mut one: impl FnMut(&mut Self, &Node)) {
        for (i, n) in nodes.iter().enumerate() {
            if i > 0 {
                self.text(", ");
            }
            self.starts(n);
            one(self, n);
        }
    }

    fn name(&mut self, n: &Node) {
        self.text(&n.val);
    }

    // ---- items ------------------------------------------------------------

    fn item(&mut self, n: &Node) {
        self.comments(&n.comments, 0);
        self.starts(n);
        match n.kind {
            Kind::Struct => self.type_item(n, "struct ", Self::param),
            Kind::Enum => self.type_item(n, "enum ", Self::variant),
            Kind::Const => {
                self.text("const ");
                self.text(last_part(&n.val));
                self.text(": ");
                self.starts(&n.kids[0]);
                self.name(&n.kids[0]);
                self.text(" = ");
                self.expr(&n.kids[1], 0, 0);
                self.text(";");
            }
            _ => self.fn_item(n),
        }
        self.newline();
    }

    fn generics(&mut self, n: &Node) {
        let params = type_params(n);
        if !params.is_empty() {
            self.text("<");
            self.separated(params, Self::name);
            self.text(">");
        }
    }

    /// One member per line, each followed by a comma.
    fn type_item(&mut self, n: &Node, keyword: &str, member: fn(&mut Self, &Node)) {
        self.text(keyword);
        self.text(last_part(&n.val));
        self.generics(n);
        if members(n).is_empty() && n.end_comments.is_empty() {
            self.text(" {}");
            return;
        }
        self.text(" {");
        self.newline();
        for m in members(n) {
            self.comments(&m.comments, 1);
            self.pad(1);
            self.starts(m);
            member(self, m);
            self.text(",");
            self.newline();
        }
        self.comments(&n.end_comments, 1);
        self.text("}");
    }

    fn param(&mut self, p: &Node) {
        self.text(&p.val);
        self.text(": ");
        if let Some(t) = p.kids.first() {
            self.starts(t);
            self.text(&t.val);
        }
    }

    fn variant(&mut self, v: &Node) {
        self.text(&v.val);
        if !v.kids.is_empty() {
            self.text("(");
            self.separated(&v.kids, Self::name);
            self.text(")");
        }
    }

    fn effects(&mut self, e: &Node) {
        self.starts(e);
        if !e.kids.is_empty() {
            self.text("uses ");
            self.separated(&e.kids, Self::name);
        }
    }

    fn fn_item(&mut self, f: &Node) {
        self.text("fn ");
        self.text(last_part(&f.val));
        self.generics(f);
        self.text("(");
        self.starts(&f.kids[0]);
        self.separated(&f.kids[0].kids, Self::param);
        self.text(")");
        self.starts(&f.kids[1]);
        if f.kids[1].val != "unit" {
            self.text(" -> ");
            self.text(&f.kids[1].val);
        }
        if !f.kids[2].kids.is_empty() {
            self.text(" ");
        }
        self.effects(&f.kids[2]);
        self.text(" ");
        self.block(&f.kids[3], 0);
    }

    // ---- statements -------------------------------------------------------

    fn block(&mut self, b: &Node, level: usize) {
        self.starts(b);
        if b.kids.is_empty() && b.end_comments.is_empty() {
            self.text("{}");
            return;
        }
        self.text("{");
        self.newline();
        for s in &b.kids {
            self.comments(&s.comments, level + 1);
            self.pad(level + 1);
            self.stmt(s, level + 1);
            self.newline();
        }
        self.comments(&b.end_comments, level + 1);
        self.pad(level);
        self.text("}");
    }

    /// A statement without the comments above it and the end of its last line.
    fn stmt(&mut self, s: &Node, level: usize) {
        self.starts(s);
        match s.kind {
            Kind::Let | Kind::LetMut => {
                self.text(if s.kind == Kind::LetMut {
                    "let mut "
                } else {
                    "let "
                });
                self.text(&s.val);
                self.starts(&s.kids[0]);
                if s.kids[0].val != "_" {
                    self.text(": ");
                    self.text(&s.kids[0].val);
                }
                self.text(" = ");
                self.expr(&s.kids[1], 0, level);
                self.text(";");
            }
            Kind::Assign => {
                self.text(&s.val);
                self.text(" = ");
                self.expr(&s.kids[0], 0, level);
                self.text(";");
            }
            Kind::AssignIndex => {
                self.expr(&s.kids[0], 0, level);
                self.text(" ");
                self.text(&s.val);
                self.text("= ");
                self.expr(&s.kids[1], 0, level);
                self.text(";");
            }
            Kind::If => self.if_chain(s, level, false),
            Kind::Match => self.match_arms(s, level),
            Kind::While => {
                self.text("while ");
                self.expr(&s.kids[0], 0, level);
                self.text(" ");
                self.block(&s.kids[1], level);
            }
            Kind::ForRange => {
                self.text("for ");
                self.text(&s.val);
                self.text(" in ");
                self.expr(&s.kids[0], 0, level);
                self.text("..");
                self.expr(&s.kids[1], 0, level);
                self.text(" ");
                self.block(&s.kids[2], level);
            }
            Kind::ForEach => {
                self.text("for ");
                self.text(&s.val);
                self.text(" in ");
                self.expr(&s.kids[0], 0, level);
                self.text(" ");
                self.block(&s.kids[1], level);
            }
            Kind::Return | Kind::Break | Kind::Continue => {
                self.jump(s, level);
                self.text(";");
            }
            Kind::ExprStmt => {
                self.expr(&s.kids[0], 0, level);
                self.text(";");
            }
            // The value of the block.
            _ => self.expr(s, 0, level),
        }
    }

    fn jump(&mut self, s: &Node, level: usize) {
        self.starts(s);
        self.text(match s.kind {
            Kind::Return => "return",
            Kind::Break => "break",
            _ => "continue",
        });
        if let Some(v) = s.kids.first() {
            self.text(" ");
            self.expr(v, 0, level);
        }
    }

    /// `if .. {} else if .. {} else {}`, on one line when `short`.
    fn if_chain(&mut self, n: &Node, level: usize, short: bool) {
        self.starts(n);
        self.text("if ");
        self.expr(&n.kids[0], 0, level);
        for (i, part) in n.kids[1..].iter().enumerate() {
            self.text(if i == 0 { " " } else { " else " });
            if part.kind == Kind::If {
                self.if_chain(part, level, short);
            } else if short {
                self.starts(part);
                self.text("{ ");
                self.expr(&part.kids[0], 0, level);
                self.text(" }");
            } else {
                self.block(part, level);
            }
        }
    }

    fn match_arms(&mut self, n: &Node, level: usize) {
        self.starts(n);
        self.text("match ");
        self.expr(&n.kids[0], 0, level);
        self.text(" {");
        self.newline();
        for arm in &n.kids[1..] {
            self.comments(&arm.comments, level + 1);
            self.pad(level + 1);
            self.arm(arm, level + 1);
            self.newline();
        }
        self.pad(level);
        self.text("}");
    }

    fn arm(&mut self, arm: &Node, level: usize) {
        self.starts(arm);
        let Some((body, patterns)) = arm.kids.split_last() else {
            return;
        };
        for (i, p) in patterns.iter().enumerate() {
            if i > 0 {
                self.text(" | ");
            }
            self.pattern(p);
        }
        self.text(" => ");
        if !is_short(body, true) {
            self.block(body, level);
            return;
        }
        self.starts(body);
        let only = &body.kids[0];
        if is_value(only) {
            self.expr(only, 0, level);
        } else {
            self.jump(only, level);
        }
        self.text(",");
    }

    fn pattern(&mut self, p: &Node) {
        self.starts(p);
        match p.kind {
            Kind::Pattern => {
                self.text(&p.val);
                if !p.kids.is_empty() {
                    self.text("(");
                    self.separated(&p.kids, Self::name);
                    self.text(")");
                }
            }
            Kind::RangePattern => {
                self.expr(&p.kids[0], 0, 0);
                self.text("..=");
                self.expr(&p.kids[1], 0, 0);
            }
            _ => self.expr(p, 0, 0),
        }
    }

    // ---- expressions ------------------------------------------------------

    /// Prints an expression, adding parentheses only where the tree needs them:
    /// around one that binds less tightly than `min`.
    fn expr(&mut self, n: &Node, min: u8, level: usize) {
        self.starts(n);
        // `Name {}` would read as the start of a block in some places.
        let unclear = n.kind == Kind::StructLit && n.kids.is_empty();
        let paren = strength(n) < min || unclear;
        if paren {
            self.text("(");
        }
        self.bare_expr(n, level);
        if paren {
            self.text(")");
        }
    }

    fn field_init(&mut self, n: &Node, level: usize) {
        self.text(&n.val);
        self.text(": ");
        self.expr(&n.kids[0], 0, level);
    }

    fn arguments(&mut self, args: &[Node], level: usize) {
        self.text("(");
        self.separated(args, |p, a| p.expr(a, 0, level));
        self.text(")");
    }

    fn bare_expr(&mut self, n: &Node, level: usize) {
        match n.kind {
            Kind::Str if !self.numbering => self.text(&quoted(&n.val, '"')),
            Kind::Char if !self.numbering => self.text(&quoted(&n.val, '\'')),
            Kind::Call if n.val.starts_with('.') => {
                self.expr(&n.kids[0], TIGHT, level);
                self.text(&n.val);
                self.arguments(&n.kids[1..], level);
            }
            Kind::Call => {
                self.text(&n.val);
                self.arguments(&n.kids, level);
            }
            Kind::Unary => {
                self.text(&n.val);
                self.expr(&n.kids[0], UNARY, level);
            }
            Kind::Ref => {
                self.text(&n.val);
                if n.val != "&" {
                    self.text(" ");
                }
                // `&&` is another operator.
                let nested = u8::from(n.kids[0].kind == Kind::Ref);
                self.expr(&n.kids[0], UNARY + nested, level);
            }
            Kind::Binary => {
                let own = binary_strength(&n.val);
                self.expr(&n.kids[0], own, level);
                self.text(" ");
                self.text(&n.val);
                self.text(" ");
                self.expr(&n.kids[1], own + 1, level);
            }
            Kind::Index => {
                self.expr(&n.kids[0], TIGHT, level);
                self.text("[");
                self.expr(&n.kids[1], 0, level);
                self.text("]");
            }
            Kind::Field => {
                self.expr(&n.kids[0], TIGHT, level);
                self.text(".");
                self.text(&n.val);
            }
            Kind::Try => {
                self.expr(&n.kids[0], TIGHT, level);
                self.text("?");
            }
            Kind::ArrayLit => {
                self.text("[");
                self.separated(&n.kids, |p, e| p.expr(e, 0, level));
                self.text("]");
            }
            Kind::ArrayRepeat => {
                self.text("[");
                self.expr(&n.kids[0], 0, level);
                self.text("; ");
                self.expr(&n.kids[1], 0, level);
                self.text("]");
            }
            Kind::StructLit => {
                self.text(&n.val);
                if n.kids.is_empty() {
                    self.text(" {}");
                    return;
                }
                self.text(" { ");
                self.separated(&n.kids, |p, f| p.field_init(f, level));
                self.text(" }");
            }
            Kind::If => self.if_chain(n, level, is_short_if(n)),
            Kind::Match => self.match_arms(n, level),
            _ => self.text(&n.val),
        }
    }
}
