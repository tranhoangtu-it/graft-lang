//! Canonical printer: the one and only text form of a tree. No options, so two
//! programs with the same tree always print byte-identical text.

use crate::ast::{category, is_value, members, type_params, Category, Kind, Node, EMPTY_LINE};
use crate::defs::last_part;
use crate::parser::{binary_strength, UNARY};

const INDENT: &str = "    ";
/// Binding strength of `if` and `match`, below every operator, and of what cannot
/// be split.
const LOOSE: u8 = 0;
const TIGHT: u8 = UNARY + 1;
/// Of `|`, the loosest operator that has a short form with `=`.
const BIT_OR: u8 = 5;

/// Where lines are broken, if they can be.
const WIDTH: usize = 100;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Write,
    /// Keep no text, only note in the nodes on which line they start.
    Number,
    /// Keep no text, only see whether it fits in the rest of the line.
    Measure,
}

struct Printer {
    out: String,
    mode: Mode,
    line: u32,
    column: usize,
    /// More than one line, or longer than `WIDTH`, while measuring.
    too_long: bool,
}

/// Prints a whole file: items separated by one blank line.
pub fn print_file(items: &[Node], end_comments: &[String]) -> String {
    print_items(items.iter(), end_comments)
}

/// Like `print_file`, for items that are not stored side by side.
pub fn print_items<'a>(items: impl Iterator<Item = &'a Node>, end_comments: &[String]) -> String {
    let mut p = Printer::new(Mode::Write);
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
    let mut p = Printer::new(Mode::Write);
    match category(n.kind) {
        Some(Category::Item) => p.item(n),
        Some(Category::Stmt) => p.stmt(n, 0, true),
        Some(Category::Block) => p.block(n, 0, true),
        Some(Category::Expr) => p.expr(n, 0, 0),
        Some(Category::Type) => p.text(&n.val),
        Some(Category::Param) => p.param(n),
        Some(Category::Effects) => p.effects(n),
        Some(Category::Arm) => p.arm(n, 0, true),
        Some(Category::Variant) => p.variant(n),
        Some(Category::FieldInit) => p.field_init(n, 0, true),
        Some(Category::Pattern) => p.pattern(n),
        None => {}
    }
    p.out.trim_end_matches('\n').to_string()
}

/// Notes in every node the line it is on when the item is printed by itself,
/// from 1, and returns how many lines that text has.
pub fn number_lines(item: &Node) -> u32 {
    let mut p = Printer::new(Mode::Number);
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

/// The one thing in a block, if nothing else is there.
fn only(b: &Node) -> Option<&Node> {
    match b.kids.as_slice() {
        [only] if b.end_comments.is_empty() && only.comments.is_empty() => Some(only),
        _ => None,
    }
}

/// The body of an arm that needs no braces. An expression without braces is the
/// value of a `match` that `has_value`.
fn bare_body(body: &Node, has_value: bool) -> Option<&Node> {
    only(body).filter(|s| match s.kind {
        Kind::Return | Kind::Break | Kind::Continue | Kind::Assign | Kind::AssignIndex => true,
        // `if` and `match` in parentheses would be a value.
        Kind::ExprStmt => !has_value && strength(&s.kids[0]) != LOOSE,
        _ => is_value(s),
    })
}

/// Whether every branch of an `if` is nothing but a value.
fn is_short_if(n: &Node) -> bool {
    n.kids[1..].iter().all(|b| match b.kind {
        Kind::If => is_short_if(b),
        _ => only(b).is_some_and(is_value),
    })
}

/// For `x = x + 1`, which is written `x += 1`: the operator and the right side.
fn compound(s: &Node) -> Option<(&str, &Node)> {
    let value = &s.kids[0];
    let is_arithmetic = value.kind == Kind::Binary && binary_strength(&value.val) >= BIT_OR;
    let own = value.kids.first()?;
    (is_arithmetic && own.kind == Kind::Var && own.val == s.val)
        .then(|| (value.val.as_str(), &value.kids[1]))
}

/// An argument that has its own lines when it is too long for one, so that the
/// parentheses around it need none.
fn breaks_itself(args: &[Node]) -> bool {
    matches!(args, [one] if match one.kind {
        Kind::ArrayLit | Kind::StructLit | Kind::Call => !one.kids.is_empty(),
        Kind::If | Kind::Match => true,
        _ => false,
    })
}

fn is_literal(n: &Node) -> bool {
    match n.kind {
        Kind::Unary => is_literal(&n.kids[0]),
        kind => matches!(
            kind,
            Kind::Int | Kind::Float | Kind::Char | Kind::Str | Kind::Bool
        ),
    }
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
    fn new(mode: Mode) -> Printer {
        Printer {
            out: String::new(),
            mode,
            line: 1,
            column: 0,
            too_long: false,
        }
    }

    fn text(&mut self, s: &str) {
        self.column += s.chars().count();
        match self.mode {
            Mode::Write => self.out.push_str(s),
            Mode::Number => {}
            Mode::Measure => self.too_long |= self.column > WIDTH,
        }
    }

    fn newline(&mut self) {
        if self.mode == Mode::Write {
            self.out.push('\n');
        }
        self.too_long = true;
        self.line += 1;
        self.column = 0;
    }

    /// Whether what `print` writes goes on the rest of this line.
    fn fits(&self, print: impl FnOnce(&mut Printer)) -> bool {
        if self.mode == Mode::Measure {
            // The question is what one line would look like.
            return true;
        }
        let mut p = Printer::new(Mode::Measure);
        p.column = self.column;
        print(&mut p);
        !p.too_long
    }

    fn pad(&mut self, level: usize) {
        for _ in 0..level {
            self.text(INDENT);
        }
    }

    /// Notes that `n` starts here.
    fn starts(&self, n: &Node) {
        if self.mode == Mode::Number {
            n.line.set(self.line);
        }
    }

    fn comments(&mut self, comments: &[String], level: usize) {
        for c in comments {
            if c == EMPTY_LINE {
                self.newline();
                continue;
            }
            self.pad(level);
            self.text("//");
            if !c.is_empty() {
                self.text(" ");
                self.text(c);
            }
            self.newline();
        }
    }

    /// The nodes between two brackets: on this line, or on a line each when they are
    /// too long for that. `inner` is what stands inside the brackets of one line.
    fn list(
        &mut self,
        brackets: [&str; 2],
        inner: &str,
        nodes: &[Node],
        level: usize,
        one: impl Fn(&mut Self, &Node, usize),
    ) {
        let flat = |p: &mut Self| {
            p.text(brackets[0]);
            p.text(inner);
            p.separated(nodes, |p, n| one(p, n, level));
            p.text(inner);
            p.text(brackets[1]);
        };
        if nodes.is_empty() || breaks_itself(nodes) || self.fits(flat) {
            flat(self);
            return;
        }
        self.text(brackets[0]);
        // Numbers and the like go side by side.
        let packed = nodes.iter().all(is_literal);
        for (i, n) in nodes.iter().enumerate() {
            let goes_on = packed
                && i > 0
                && self.fits(|p| {
                    p.text(" ");
                    one(p, n, level + 1);
                    p.text(",");
                });
            if goes_on {
                self.text(" ");
            } else {
                self.newline();
                self.pad(level + 1);
            }
            self.starts(n);
            one(self, n, level + 1);
            self.text(",");
        }
        self.newline();
        self.pad(level);
        self.text(brackets[1]);
    }

    fn separated(&mut self, nodes: &[Node], mut one: impl FnMut(&mut Self, &Node)) {
        for (i, n) in nodes.iter().enumerate() {
            if self.mode == Mode::Measure && self.too_long {
                return;
            }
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
        self.starts(&f.kids[0]);
        self.list(["(", ")"], "", &f.kids[0].kids, 0, |p, n, _| p.param(n));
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
        self.block(&f.kids[3], 0, f.kids[1].val != "unit");
    }

    // ---- statements -------------------------------------------------------

    /// `has_value` says whether an expression that ends the block would be its value
    /// or that of the function.
    fn block(&mut self, b: &Node, level: usize, has_value: bool) {
        self.starts(b);
        if b.kids.is_empty() && b.end_comments.is_empty() {
            self.text("{}");
            return;
        }
        self.text("{");
        self.newline();
        for (i, s) in b.kids.iter().enumerate() {
            self.comments(&s.comments, level + 1);
            self.pad(level + 1);
            self.stmt(s, level + 1, has_value && i + 1 == b.kids.len());
            self.newline();
        }
        self.comments(&b.end_comments, level + 1);
        self.pad(level);
        self.text("}");
    }

    /// A statement without the comments above it and the end of its last line.
    fn stmt(&mut self, s: &Node, level: usize, has_value: bool) {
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
            Kind::If => self.if_chain(s, level, false, has_value && s.kids.len() == 3),
            Kind::Match => self.match_arms(s, level, has_value),
            Kind::While => {
                self.text("while ");
                self.expr(&s.kids[0], 0, level);
                self.text(" ");
                self.block(&s.kids[1], level, false);
            }
            Kind::ForRange | Kind::ForThrough => {
                self.text("for ");
                self.text(&s.val);
                self.text(" in ");
                self.expr(&s.kids[0], 0, level);
                self.text(match s.kind {
                    Kind::ForRange => "..",
                    _ => "..=",
                });
                self.expr(&s.kids[1], 0, level);
                self.text(" ");
                self.block(&s.kids[2], level, false);
            }
            Kind::ForEach => {
                self.text("for ");
                self.text(&s.val);
                self.text(" in ");
                self.expr(&s.kids[0], 0, level);
                self.text(" ");
                self.block(&s.kids[1], level, false);
            }
            // The value of the block.
            _ if is_value(s) => self.expr(s, 0, level),
            _ => {
                self.simple(s, level);
                self.text(";");
            }
        }
    }

    /// A statement without a block and without the `;` after it.
    fn simple(&mut self, s: &Node, level: usize) {
        self.starts(s);
        match s.kind {
            Kind::Assign => {
                self.text(&s.val);
                self.text(" ");
                let value = match compound(s) {
                    Some((op, value)) => {
                        // The nodes that are not written are on this line too.
                        self.starts(&s.kids[0]);
                        self.starts(&s.kids[0].kids[0]);
                        self.text(op);
                        value
                    }
                    None => &s.kids[0],
                };
                self.text("= ");
                self.expr(value, 0, level);
            }
            Kind::AssignIndex => {
                self.expr(&s.kids[0], 0, level);
                self.text(" ");
                self.text(&s.val);
                self.text("= ");
                self.expr(&s.kids[1], 0, level);
            }
            Kind::Return => {
                self.text("return");
                if let Some(v) = s.kids.first() {
                    self.text(" ");
                    self.expr(v, 0, level);
                }
            }
            Kind::Break => self.text("break"),
            Kind::Continue => self.text("continue"),
            Kind::ExprStmt => self.expr(&s.kids[0], 0, level),
            _ => self.expr(s, 0, level),
        }
    }

    /// `if .. {} else if .. {} else {}`, on one line when `short`.
    fn if_chain(&mut self, n: &Node, level: usize, short: bool, has_value: bool) {
        self.starts(n);
        self.text("if ");
        self.expr(&n.kids[0], 0, level);
        for (i, part) in n.kids[1..].iter().enumerate() {
            self.text(if i == 0 { " " } else { " else " });
            if part.kind == Kind::If {
                self.if_chain(part, level, short, has_value && part.kids.len() == 3);
            } else if short {
                self.starts(part);
                self.text("{ ");
                self.expr(&part.kids[0], 0, level);
                self.text(" }");
            } else {
                self.block(part, level, has_value);
            }
        }
    }

    fn match_arms(&mut self, n: &Node, level: usize, has_value: bool) {
        self.starts(n);
        self.text("match ");
        self.expr(&n.kids[0], 0, level);
        self.text(" {");
        self.newline();
        for arm in &n.kids[1..] {
            self.comments(&arm.comments, level + 1);
            self.pad(level + 1);
            self.arm(arm, level + 1, has_value);
            self.newline();
        }
        self.comments(&n.end_comments, level + 1);
        self.pad(level);
        self.text("}");
    }

    fn arm(&mut self, arm: &Node, level: usize, has_value: bool) {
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
        match bare_body(body, has_value) {
            Some(only) => {
                self.starts(body);
                self.simple(only, level);
                self.text(",");
            }
            None => self.block(body, level, has_value),
        }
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

    /// `name: value`, or in a list of several just `name` for a variable called that.
    fn field_init(&mut self, n: &Node, level: usize, several: bool) {
        let value = &n.kids[0];
        if several && value.kind == Kind::Var && value.val == n.val {
            self.expr(value, 0, level);
            return;
        }
        self.text(&n.val);
        self.text(": ");
        self.expr(value, 0, level);
    }

    fn arguments(&mut self, args: &[Node], level: usize) {
        self.list(["(", ")"], "", args, level, |p, a, l| p.expr(a, 0, l));
    }

    /// `a + b + c`, with a line for each operand when they are too long for one.
    fn binary(&mut self, n: &Node, level: usize) {
        let own = binary_strength(&n.val);
        let flat = |p: &mut Self| {
            p.expr(&n.kids[0], own, level);
            p.text(" ");
            p.text(&n.val);
            p.text(" ");
            p.expr(&n.kids[1], own + 1, level);
        };
        if self.fits(flat) {
            flat(self);
            return;
        }
        let mut rest = Vec::new();
        let mut first = n;
        while first.kind == Kind::Binary && binary_strength(&first.val) == own {
            rest.push(first);
            first = &first.kids[0];
        }
        for inner in &rest[1..] {
            self.starts(inner);
        }
        self.expr(first, own, level + 1);
        for part in rest.into_iter().rev() {
            self.newline();
            self.pad(level + 1);
            self.text(&part.val);
            self.text(" ");
            self.expr(&part.kids[1], own + 1, level + 1);
        }
    }

    fn bare_expr(&mut self, n: &Node, level: usize) {
        match n.kind {
            Kind::Str => self.text(&quoted(&n.val, '"')),
            Kind::Char => self.text(&quoted(&n.val, '\'')),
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
            Kind::Binary => self.binary(n, level),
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
                self.list(["[", "]"], "", &n.kids, level, |p, e, l| p.expr(e, 0, l));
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
                self.text(" ");
                // `Name { x }` alone could be a name and a block.
                let several = n.kids.len() > 1;
                self.list(["{", "}"], " ", &n.kids, level, |p, f, l| {
                    p.field_init(f, l, several);
                });
            }
            Kind::If => {
                let short = is_short_if(n) && self.fits(|p| p.if_chain(n, level, true, true));
                self.if_chain(n, level, short, true);
            }
            Kind::Match => self.match_arms(n, level, true),
            _ => self.text(&n.val),
        }
    }
}
