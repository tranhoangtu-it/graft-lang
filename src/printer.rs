//! Canonical printer: the one and only text form of a tree. No options, so two
//! programs with the same tree always print byte-identical text.

use crate::ast::{
    category, gives_nothing, is_static, is_value, members, type_params, Category, Kind, Node,
    EMPTY_LINE, LAZY,
};
use crate::defs::{last_part, module_of, own_part};
use crate::names;
use crate::parser::{binary_strength, number_type, UNARY};
use crate::template;
use crate::types::is_tuple;

const INDENT: &str = "    ";
/// Binding strength of `if` and `match`, below every operator, and of what cannot
/// be split.
const LOOSE: u8 = 0;
const TIGHT: u8 = UNARY + 1;
/// Of `as`, below nearly every operator: a `<` or a `+` after the type would belong to it.
const CONVERSION: u8 = 1;
/// Of `|`, the loosest operator that has a short form with `=`.
const BIT_OR: u8 = 5;

/// Where lines are broken, if they can be.
const WIDTH: usize = 100;

/// How deep a block may be nested in others on one line: `for x in v { if x > 0 { n += 1; } }`.
const NESTED: usize = 1;

/// What the expression at the end of a block is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tail {
    Nobody,
    /// The value of the block.
    Value,
    /// What the function returns.
    Return,
}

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
    /// How deep the item is in the modules of its file.
    base: usize,
    line: u32,
    column: usize,
    /// More than one line, or longer than `WIDTH`, while measuring.
    too_long: bool,
}

/// Prints a whole file of the root: items separated by one blank line.
pub fn print_file(items: &[Node], end_comments: &[String]) -> String {
    print_items(items.iter(), end_comments, "")
}

/// Prints a file that is `module`. What is in a module inside of it stands in `mod name { .. }`.
pub fn print_items<'a>(
    items: impl Iterator<Item = &'a Node>,
    end_comments: &[String],
    module: &str,
) -> String {
    let mut p = Printer::new(Mode::Write);
    let mut any = false;
    let mut current = "";
    for it in items {
        let inside = inside_of(it, module);
        let (closed, opened) = steps(current, inside);
        p.close_modules(closed);
        if any {
            p.newline();
        }
        for name in opened {
            p.pad(0);
            p.text("mod ");
            p.text(name);
            p.text(" {");
            p.newline();
            p.base += 1;
        }
        current = inside;
        any = true;
        p.item(it);
    }
    p.close_modules(p.base);
    if !end_comments.is_empty() {
        if any {
            p.newline();
        }
        p.comments(end_comments, 0);
    }
    p.out
}

/// Prints an item by itself, as it stands `depth` modules deep in its file.
pub(crate) fn print_item(item: &Node, depth: usize) -> String {
    let mut p = Printer::new(Mode::Write);
    p.base = depth;
    p.item(item);
    p.out
}

/// The module in the file `module` that the item stands in; empty beside the others.
pub(crate) fn inside_of<'n>(item: &'n Node, module: &str) -> &'n str {
    let of = module_of(&item.val);
    match module {
        "" => of,
        _ => {
            let rest = of.strip_prefix(module).unwrap_or_default();
            rest.strip_prefix("::").unwrap_or_default()
        }
    }
}

/// How many modules a module is inside of, with itself.
pub(crate) fn depth_of(inside: &str) -> usize {
    match inside {
        "" => 0,
        path => path.split("::").count(),
    }
}

/// How many modules end between an item in `from` and the next one in `to`, and those that
/// start there. Each takes a line.
fn steps<'n>(from: &str, to: &'n str) -> (usize, impl Iterator<Item = &'n str>) {
    let same = from
        .split("::")
        .zip(to.split("::"))
        .take_while(|(a, b)| a == b && !a.is_empty())
        .count();
    let opened = to.split("::").skip(same).filter(|name| !name.is_empty());
    (depth_of(from) - same, opened)
}

/// The lines between an item in the module `from` of a file and one in `to` after it, besides the
/// empty one.
pub(crate) fn lines_between(from: &str, to: &str) -> usize {
    let (closed, opened) = steps(from, to);
    closed + opened.count()
}

/// Prints one node as a snippet (no trailing newline) that `parse_snippet`
/// accepts for the node's category. Used to build patch text.
pub fn print_snippet(n: &Node) -> String {
    let mut p = Printer::new(Mode::Write);
    match category(n.kind) {
        Some(Category::Item) => p.item(n),
        Some(Category::Stmt) => p.stmt(n, 0, Tail::Value),
        Some(Category::Block) => p.block(n, 0, Tail::Value),
        Some(Category::Expr) => p.expr(n, 0, 0),
        Some(Category::Type) => p.text(&n.val),
        Some(Category::Param) => p.param(n),
        Some(Category::Effects) => p.effects(n),
        Some(Category::Arm) => p.arm(n, 0, Tail::Value),
        Some(Category::Variant) => p.variant(n),
        Some(Category::FieldInit) => p.field_init(n, 0, true),
        Some(Category::Pattern) => p.pattern(n),
        None => {}
    }
    p.out.trim_end_matches('\n').to_string()
}

/// Notes in every node the line it is on when the item is printed by itself,
/// from 1, and returns how many lines that text has. It stands `depth` modules deep.
pub fn number_lines(item: &Node, depth: usize) -> u32 {
    let mut p = Printer::new(Mode::Number);
    p.base = depth;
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
/// value of a `match` that has one.
fn bare_body(body: &Node, tail: Tail) -> Option<&Node> {
    only(body).filter(|s| match s.kind {
        Kind::Return
        | Kind::Break
        | Kind::Continue
        | Kind::Assign
        | Kind::AssignIndex
        | Kind::AssignTuple => true,
        // `if` and `match` in parentheses would be a value.
        Kind::ExprStmt => tail == Tail::Nobody && strength(&s.kids[0]) != LOOSE,
        _ => is_value(s),
    })
}

/// What a function returns at its end, which is written without `return`.
fn returned(s: &Node, tail: Tail) -> Option<&Node> {
    let value = s.kids.first().filter(|_| s.kind == Kind::Return)?;
    (tail == Tail::Return && strength(value) != LOOSE).then_some(value)
}

/// Whether a block can stand on one line if there is room: with at most one statement,
/// which has blocks of its own at most `deep` levels down.
fn is_short(b: &Node, deep: usize) -> bool {
    if b.kids.is_empty() {
        return b.end_comments.is_empty();
    }
    let Some(s) = only(b) else {
        return false;
    };
    let blocks = match s.kind {
        Kind::If => &s.kids[1..],
        Kind::While => &s.kids[1..],
        Kind::ForRange | Kind::ForThrough => &s.kids[2..],
        Kind::ForEach => &s.kids[1..],
        Kind::Match => return false,
        _ => return true,
    };
    deep > 0 && blocks.iter().all(|b| is_short_part(b, deep - 1))
}

/// The same for a branch of an `if`, which can be another `if`.
fn is_short_part(part: &Node, deep: usize) -> bool {
    match part.kind {
        Kind::If => part.kids[1..].iter().all(|b| is_short_part(b, deep)),
        _ => is_short(part, deep),
    }
}

/// `match value { pattern => { .. } _ => { .. } }`, which is written with `if let`: the
/// pattern and the two blocks.
fn one_pattern(n: &Node) -> Option<(&Node, &Node, &Node)> {
    let [_, first, other] = n.kids.as_slice() else {
        return None;
    };
    let ([pattern, then], [any, otherwise]) = (first.kids.as_slice(), other.kids.as_slice()) else {
        return None;
    };
    let is_plain =
        n.end_comments.is_empty() && first.comments.is_empty() && other.comments.is_empty();
    let names_variant = pattern.kind == Kind::Pattern
        && (!pattern.kids.is_empty() || pattern.val.contains("::") || pattern.val == "none");
    let is_rest = any.kind == Kind::Pattern && any.val == "_" && any.kids.is_empty();
    let fits =
        n.kind == Kind::Match && is_plain && first.comments.is_empty() && names_variant && is_rest;
    fits.then_some((pattern, then, otherwise))
}

/// The block of `match 0 { _ => { .. } }`, which is how one stands in the tree that has
/// variables of its own and belongs to nothing.
fn own_block(n: &Node) -> Option<&Node> {
    let [value, arm] = n.kids.as_slice() else {
        return None;
    };
    let [any, body] = arm.kids.as_slice() else {
        return None;
    };
    let is_plain = n.end_comments.is_empty() && arm.comments.is_empty();
    let is_any = any.kind == Kind::Pattern && any.val == "_" && any.kids.is_empty();
    (value.kind == Kind::Int && value.val == "0" && is_plain && is_any).then_some(body)
}

/// A loop without an end around a `match` that leaves it, which is `while let`: the
/// pattern, the value and the body.
fn while_let(s: &Node) -> Option<(&Node, &Node, &Node)> {
    let step = only(&s.kids[1]).filter(|_| is_forever(s))?;
    let (pattern, body, otherwise) = one_pattern(step)?;
    let leaves = only(otherwise)
        .is_some_and(|s| s.kind == Kind::Break && s.val.is_empty() && s.kids.is_empty());
    leaves.then_some((pattern, &step.kids[0], body))
}

/// Whether `n` is the variable `text` names, or the tuple of all it names.
fn is_named(n: &Node, text: &str) -> bool {
    match names::parts(text) {
        None => n.kind == Kind::Var && n.val == text,
        Some(parts) => {
            let same = |(part, text): (&Node, &str)| is_named(&part.kids[0], text);
            n.kind == Kind::StructLit
                && is_tuple(&n.val)
                && n.kids.len() == parts.len()
                && n.kids.iter().zip(parts).all(same)
        }
    }
}

/// The types of the values of `struct Name(A, B);`, which is an enum with one variant of
/// the same name.
fn numbered(n: &Node) -> Option<&[Node]> {
    let [only] = members(n) else {
        return None;
    };
    let is_plain = only.comments.is_empty() && n.end_comments.is_empty();
    let has_types = only.kids.iter().all(|k| k.kind == Kind::Type);
    (is_plain && has_types && only.val == last_part(&n.val)).then_some(&only.kids)
}

fn is_forever(s: &Node) -> bool {
    s.kids[0].kind == Kind::Bool && s.kids[0].val == "true"
}

/// `let x = match value { some(x) => x, _ => { return; } };`, which is written
/// `let some(x) = value else { return; };`: the pattern, the value and the block.
fn let_else(s: &Node) -> Option<(&Node, &Node, &Node)> {
    let [ty, init] = s.kids.as_slice() else {
        return None;
    };
    let (pattern, then, otherwise) = one_pattern(init)?;
    let bound = crate::ast::binding(pattern);
    let names = names::kept(bound.iter().map(|b| b.val.as_str()));
    let hands_on = only(then).is_some_and(|v| is_named(v, &names));
    // The same ones can be changed, in the pattern and after it.
    let changing: Vec<String> = bound.iter().flat_map(|b| names::changing(&b.val)).collect();
    let all = changing
        .iter()
        .fold(names, |all, one| names::with_mut(&all, one));
    let own = match s.kind {
        Kind::LetMut => format!("mut {}", s.val),
        _ => s.val.clone(),
    };
    let last = otherwise.kids.last()?;
    let leaves = !is_value(last) && !matches!(last.kind, Kind::If | Kind::Match);
    let is_let = matches!(s.kind, Kind::Let | Kind::LetMut | Kind::LetTuple);
    let fits = is_let && ty.val == "_" && all == own && hands_on && leaves;
    fits.then_some((pattern, &init.kids[0], otherwise))
}

/// `let [a, b] = match list { parts if len(parts) == 2 => parts, _ => { return; } };`, which
/// is written `let [a, b] = list else { return; };`: the list and the block.
fn list_else(s: &Node) -> Option<(&Node, &Node)> {
    let [ty, init] = s.kids.as_slice() else {
        return None;
    };
    let [list, fits, other] = init.kids.as_slice() else {
        return None;
    };
    let ([pattern, guard, then], [rest, otherwise]) = (fits.kids.as_slice(), other.kids.as_slice())
    else {
        return None;
    };
    let count = names::is_list(&s.val).then(|| names::parts(&s.val).map(|p| p.len()))??;
    let is_parts = |n: &Node| is_named(n, "parts");
    let [cond] = guard.kids.as_slice() else {
        return None;
    };
    let [length, wanted] = cond.kids.as_slice() else {
        return None;
    };
    let is_condition = cond.kind == Kind::Binary
        && cond.val == "=="
        && length.kind == Kind::Call
        && length.val == "len"
        && length.kids.len() == 1
        && is_parts(&length.kids[0])
        && wanted.kind == Kind::Int
        && wanted.val == count.to_string();
    let last = otherwise.kids.last()?;
    let leaves = !is_value(last) && !matches!(last.kind, Kind::If | Kind::Match);
    let is_it = s.kind == Kind::LetTuple
        && ty.val == "_"
        && init.kind == Kind::Match
        && init.end_comments.is_empty()
        && fits.comments.is_empty()
        && other.comments.is_empty()
        && pattern.kind == Kind::Pattern
        && pattern.val == "parts"
        && pattern.kids.is_empty()
        && only(then).is_some_and(is_parts)
        && rest.val == "_"
        && is_condition
        && leaves;
    is_it.then_some((list, otherwise))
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
fn breaks_itself(args: &[&Node]) -> bool {
    // The block of a lambda at the end goes on below the line of the call, and so does a
    // `match` that is all of it.
    let has_block = |n: &&Node| {
        let has_lines = |body: &Node| match lambda_value(body) {
            Some(value) => value.kind == Kind::Match,
            None => true,
        };
        n.kind == Kind::Lambda && n.kids.last().is_some_and(has_lines)
    };
    args.last().is_some_and(has_block)
        || matches!(args, [one] if match one.kind {
            Kind::ArrayLit | Kind::StructLit | Kind::Call => !one.kids.is_empty(),
            Kind::If | Kind::Match | Kind::Loop => true,
            _ => false,
        })
}

/// The body of a lambda that is written without braces.
fn lambda_value(body: &Node) -> Option<&Node> {
    let body = Some(body).filter(|b| b.val.is_empty())?;
    only(body).filter(|v| is_value(v) || matches!(v.kind, Kind::If | Kind::Match))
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
        Kind::As => CONVERSION,
        Kind::If | Kind::Match | Kind::Loop | Kind::Lambda | Kind::Range => LOOSE,
        _ => TIGHT,
    }
}

impl Printer {
    fn new(mode: Mode) -> Printer {
        Printer {
            out: String::new(),
            mode,
            base: 0,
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
        p.base = self.base;
        p.column = self.column;
        print(&mut p);
        !p.too_long
    }

    fn pad(&mut self, level: usize) {
        for _ in 0..self.base + level {
            self.text(INDENT);
        }
    }

    fn close_modules(&mut self, count: usize) {
        for _ in 0..count {
            self.base -= 1;
            self.pad(0);
            self.text("}");
            self.newline();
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
        nodes: &[&Node],
        level: usize,
        one: impl Fn(&mut Self, &Node, usize),
    ) {
        let flat = |p: &mut Self| {
            p.text(brackets[0]);
            p.text(inner);
            p.separated(nodes.iter().copied(), |p, n| one(p, n, level));
            p.text(inner);
            p.text(brackets[1]);
        };
        if nodes.is_empty() || breaks_itself(nodes) || self.fits(flat) {
            flat(self);
            return;
        }
        self.text(brackets[0]);
        // Numbers and the like go side by side.
        let packed = nodes.iter().all(|n| is_literal(n));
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

    fn separated<'n>(
        &mut self,
        nodes: impl IntoIterator<Item = &'n Node>,
        mut one: impl FnMut(&mut Self, &'n Node),
    ) {
        for (i, n) in nodes.into_iter().enumerate() {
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
        self.pad(0);
        self.starts(n);
        match n.kind {
            Kind::Struct => self.type_item(n, "struct ", Self::param),
            Kind::Enum if numbered(n).is_some() => {
                let Some(types) = numbered(n) else {
                    return;
                };
                // The one variant stands where the struct does.
                members(n).iter().for_each(|m| self.starts(m));
                self.text("struct ");
                self.text(last_part(&n.val));
                self.generics(n);
                if !types.is_empty() {
                    self.text("(");
                    self.separated(types, Self::name);
                    self.text(")");
                }
                self.text(";");
            }
            Kind::Enum => self.type_item(n, "enum ", Self::variant),
            Kind::Const => {
                self.text("const ");
                self.text(own_part(&n.val));
                self.text(": ");
                self.starts(&n.kids[0]);
                self.name(&n.kids[0]);
                self.text(" = ");
                self.expr(&n.kids[1], 0, 0);
                self.text(";");
            }
            Kind::Trait => self.trait_item(n),
            _ if is_static(n) => self.static_item(n),
            _ => self.fn_item(n),
        }
        self.newline();
    }

    fn generics(&mut self, n: &Node) {
        let params = type_params(n);
        if !params.is_empty() {
            n.kids.last().into_iter().for_each(|g| self.starts(g));
            self.text("<");
            self.separated(params, |p, param| {
                let bound = param.kids.first().and_then(|b| b.ty.get());
                if let Some(ty) = bound.and_then(number_type) {
                    p.text("const ");
                    p.name(param);
                    p.text(": ");
                    p.text(&ty.name());
                    return;
                }
                p.name(param);
                p.bounds(&param.kids);
            });
            self.text(">");
        }
    }

    /// `: A + B`
    fn bounds(&mut self, traits: &[Node]) {
        for (i, t) in traits.iter().enumerate() {
            self.text(if i == 0 { ": " } else { " + " });
            self.starts(t);
            self.name(t);
        }
    }

    fn trait_item(&mut self, n: &Node) {
        self.text("trait ");
        self.text(last_part(&n.val));
        self.generics(n);
        let Some((above, asked)) = members(n).split_first() else {
            return;
        };
        self.starts(above);
        self.bounds(&above.kids);
        if asked.is_empty() && n.end_comments.is_empty() {
            self.text(" {}");
            return;
        }
        self.text(" {");
        self.newline();
        for m in asked {
            self.comments(&m.comments, 1);
            self.pad(1);
            self.starts(m);
            match m.kind {
                Kind::Fn => self.fn_header(m, 1),
                Kind::Const => {
                    self.text("const ");
                    self.param(m);
                }
                _ => {
                    self.text("type ");
                    self.name(m);
                }
            }
            self.text(";");
            self.newline();
        }
        self.comments(&n.end_comments, 1);
        self.pad(0);
        self.text("}");
    }

    /// The members between braces, on one line if they fit there, else on a line each.
    fn type_item(&mut self, n: &Node, keyword: &str, member: fn(&mut Self, &Node)) {
        self.text(keyword);
        self.text(last_part(&n.val));
        self.generics(n);
        if members(n).is_empty() && n.end_comments.is_empty() {
            self.text(" {}");
            return;
        }
        let flat = |p: &mut Self| {
            p.text(" { ");
            p.separated(members(n), member);
            p.text(" }");
        };
        let is_plain =
            n.end_comments.is_empty() && members(n).iter().all(|m| m.comments.is_empty());
        if is_plain && self.fits(flat) {
            flat(self);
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
        self.pad(0);
        self.text("}");
    }

    fn param(&mut self, p: &Node) {
        if p.kind == Kind::ParamMut {
            self.text("mut ");
        }
        self.text(&p.val);
        self.text(": ");
        if let Some(t) = p.kids.first() {
            self.starts(t);
            self.text(&t.val);
        }
    }

    fn variant(&mut self, v: &Node) {
        self.text(&v.val);
        if v.kids.first().is_some_and(|k| k.kind == Kind::Param) {
            self.text(" { ");
            self.separated(&v.kids, Self::param);
            self.text(" }");
        } else if !v.kids.is_empty() {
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

    /// A function up to its body.
    fn fn_header(&mut self, f: &Node, level: usize) {
        self.text("fn ");
        self.text(own_part(&f.val));
        self.generics(f);
        self.starts(&f.kids[0]);
        let params: Vec<&Node> = f.kids[0].kids.iter().collect();
        self.list(["(", ")"], "", &params, level, |p, n, _| p.param(n));
        self.starts(&f.kids[1]);
        if f.kids[1].val != "unit" {
            self.text(" -> ");
            self.text(&f.kids[1].val);
        }
        if !f.kids[2].kids.is_empty() {
            self.text(" ");
        }
        self.effects(&f.kids[2]);
    }

    /// `static NAME: type = value;`
    fn static_item(&mut self, f: &Node) {
        let is_lazy = f.kids[2].val == LAZY;
        self.text("static ");
        self.text(own_part(&f.val));
        self.generics(f);
        self.text(": ");
        self.starts(&f.kids[1]);
        if is_lazy {
            self.text("LazyLock<");
        }
        self.name(&f.kids[1]);
        if is_lazy {
            self.text(">");
        }
        if !f.kids[2].kids.is_empty() {
            self.text(" ");
        }
        self.effects(&f.kids[2]);
        self.text(" = ");
        let body = &f.kids[3];
        if is_lazy {
            self.text("LazyLock::new(|| ");
        }
        let value = only(body).filter(|s| s.kind == Kind::Return);
        match value.and_then(|s| s.kids.first()) {
            Some(value) => {
                self.starts(body);
                self.starts(&body.kids[0]);
                self.expr(value, 0, 0);
            }
            None => self.block(body, 0, Tail::Return),
        }
        if is_lazy {
            self.text(")");
        }
        self.text(";");
    }

    fn fn_item(&mut self, f: &Node) {
        self.fn_header(f, 0);
        self.text(" ");
        let returns = !gives_nothing(f);
        let tail = if returns { Tail::Return } else { Tail::Nobody };
        // A function with a loop or an `if` in it is easier to read on several lines.
        let body = &f.kids[3];
        let flat = is_short(body, 0) && self.fits(|p| p.flat_block(body, 0, tail));
        self.block_as(body, 0, tail, flat);
    }

    // ---- statements -------------------------------------------------------

    fn block(&mut self, b: &Node, level: usize, tail: Tail) {
        let flat = is_short(b, NESTED) && self.fits(|p| p.flat_block(b, level, tail));
        self.block_as(b, level, tail, flat);
    }

    fn block_as(&mut self, b: &Node, level: usize, tail: Tail, flat: bool) {
        if flat || b.kids.is_empty() && b.end_comments.is_empty() {
            self.flat_block(b, level, tail);
        } else {
            self.open_block(b, level, tail);
        }
    }

    fn flat_block(&mut self, b: &Node, level: usize, tail: Tail) {
        self.starts(b);
        let Some(s) = b.kids.first() else {
            self.text("{}");
            return;
        };
        self.text("{ ");
        self.stmt(s, level, tail);
        self.text(" }");
    }

    fn open_block(&mut self, b: &Node, level: usize, tail: Tail) {
        self.starts(b);
        self.text("{");
        self.newline();
        for (i, s) in b.kids.iter().enumerate() {
            self.comments(&s.comments, level + 1);
            self.pad(level + 1);
            let is_last = i + 1 == b.kids.len();
            self.stmt(s, level + 1, if is_last { tail } else { Tail::Nobody });
            self.newline();
        }
        self.comments(&b.end_comments, level + 1);
        self.pad(level);
        self.text("}");
    }

    /// A statement without the comments above it and the end of its last line.
    fn stmt(&mut self, s: &Node, level: usize, tail: Tail) {
        self.starts(s);
        match s.kind {
            Kind::Let | Kind::LetMut | Kind::LetTuple => {
                if let Some((pattern, value, otherwise)) = let_else(s) {
                    self.starts_whole(s);
                    self.text("let ");
                    self.pattern(pattern);
                    self.text(" = ");
                    self.expr(value, 0, level);
                    self.text(" else ");
                    self.starts_whole(&s.kids[1].kids[2]);
                    self.block(otherwise, level, Tail::Nobody);
                    self.text(";");
                    return;
                }
                if let Some((list, otherwise)) = list_else(s) {
                    self.starts_whole(s);
                    self.text("let ");
                    self.text(&s.val);
                    self.text(" = ");
                    self.expr(list, 0, level);
                    self.text(" else ");
                    self.starts_whole(&s.kids[1].kids[2]);
                    self.block(otherwise, level, Tail::Nobody);
                    self.text(";");
                    return;
                }
                let has_value = !crate::ast::is_unset(&s.kids[1]);
                self.text(if s.kind == Kind::LetMut && has_value {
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
                if has_value {
                    self.text(" = ");
                    self.expr(&s.kids[1], 0, level);
                }
                self.text(";");
            }
            Kind::If => self.if_chain(s, level, tail),
            Kind::Match => match own_block(s) {
                Some(body) => {
                    self.starts(&s.kids[0]);
                    self.starts(&s.kids[1]);
                    self.starts(&s.kids[1].kids[0]);
                    self.block(body, level, tail);
                }
                None => self.match_(s, level, tail),
            },
            Kind::While => {
                if let Some((pattern, value, body)) = while_let(s) {
                    self.starts_whole(s);
                    self.text("while let ");
                    self.pattern(pattern);
                    self.text(" = ");
                    self.expr(value, 0, level);
                    self.text(" ");
                    self.block(body, level, Tail::Nobody);
                    return;
                }
                if is_forever(s) {
                    self.starts(&s.kids[0]);
                    self.text("loop ");
                } else {
                    self.text("while ");
                    self.expr(&s.kids[0], 0, level);
                    self.text(" ");
                }
                self.block(&s.kids[1], level, Tail::Nobody);
            }
            Kind::Labeled => {
                self.text(&format!("'{}: ", s.val));
                self.stmt(&s.kids[0], level, Tail::Nobody);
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
                self.block(&s.kids[2], level, Tail::Nobody);
            }
            Kind::ForEach => {
                self.text("for ");
                match crate::names::of_loop(&s.val) {
                    (Some(i), x) if crate::names::is_counted(&s.val) => {
                        self.text(&format!("({i}, {x}) in "));
                        let items = &s.kids[0];
                        let (items, how) = match items.kind {
                            Kind::Ref => {
                                self.starts(items);
                                (&items.kids[0], ".iter_mut().enumerate()")
                            }
                            _ => (items, ".enumerate()"),
                        };
                        self.expr(items, TIGHT, level);
                        self.text(how);
                    }
                    _ => {
                        self.text(&s.val);
                        self.text(" in ");
                        self.expr(&s.kids[0], 0, level);
                    }
                }
                self.text(" ");
                self.block(&s.kids[1], level, Tail::Nobody);
            }
            // The value of the block.
            _ if is_value(s) => self.expr(s, 0, level),
            _ => match returned(s, tail) {
                Some(value) => self.expr(value, 0, level),
                None => {
                    self.simple(s, level);
                    if s.kind != Kind::ExprStmt || s.val.is_empty() {
                        self.text(";");
                    }
                }
            },
        }
    }

    /// Notes that all of `n` starts here, before it is written in a form that leaves out
    /// some of its nodes.
    fn starts_whole(&self, n: &Node) {
        if self.mode == Mode::Number {
            self.starts(n);
            n.kids.iter().for_each(|k| self.starts_whole(k));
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
                // What is at the place, not the place that the variable stands for.
                if s.kids[0].kind == Kind::Var {
                    self.text("*");
                }
                self.expr(&s.kids[0], 0, level);
                self.text(" ");
                self.text(&s.val);
                self.text("= ");
                self.expr(&s.kids[1], 0, level);
            }
            Kind::AssignTuple => {
                if let Some((value, places)) = s.kids.split_last() {
                    self.text("(");
                    self.separated(places, |p, n| p.expr(n, 0, level));
                    self.text(") = ");
                    self.expr(value, 0, level);
                }
            }
            Kind::Return => {
                self.text("return");
                if let Some(v) = s.kids.first() {
                    self.text(" ");
                    self.expr(v, 0, level);
                }
            }
            Kind::Break | Kind::Continue => {
                self.text(s.kind.name());
                if !s.val.is_empty() {
                    self.text(&format!(" '{}", s.val));
                }
                if let Some(v) = s.kids.first() {
                    self.text(" ");
                    // The name of a loop here would be taken for the one to leave.
                    let has_label = v.kind == Kind::Loop && !v.val.is_empty();
                    self.expr(v, u8::from(has_label), level);
                }
            }
            Kind::ExprStmt => self.expr(&s.kids[0], 0, level),
            _ => self.expr(s, 0, level),
        }
    }

    /// `if .. {} else if .. {} else {}`, on one line if there is room and little in it.
    fn if_chain(&mut self, n: &Node, level: usize, tail: Tail) {
        let is_short = n.kids[1..].iter().all(|b| is_short_part(b, 0));
        let flat = is_short && self.fits(|p| p.if_parts(n, level, tail, true));
        self.if_parts(n, level, tail, flat);
    }

    fn if_parts(&mut self, n: &Node, level: usize, tail: Tail, flat: bool) {
        self.starts(n);
        self.text("if ");
        self.expr(&n.kids[0], 0, level);
        // Without `else` there is no value.
        let tail = if n.kids.len() == 3 {
            tail
        } else {
            Tail::Nobody
        };
        for (i, part) in n.kids[1..].iter().enumerate() {
            self.text(if i == 0 { " " } else { " else " });
            if part.kind == Kind::If {
                self.if_parts(part, level, tail, flat);
            } else {
                self.block_as(part, level, tail, flat);
            }
        }
    }

    fn match_(&mut self, n: &Node, level: usize, tail: Tail) {
        let Some((pattern, then, otherwise)) = one_pattern(n) else {
            return self.match_arms(n, level, tail);
        };
        let flat = is_short_part(then, 0)
            && is_short_part(otherwise, 0)
            && self.fits(|p| p.if_let(n, (pattern, then, otherwise), level, tail, true));
        self.starts_whole(n);
        self.if_let(n, (pattern, then, otherwise), level, tail, flat);
    }

    fn if_let(
        &mut self,
        n: &Node,
        (pattern, then, otherwise): (&Node, &Node, &Node),
        level: usize,
        tail: Tail,
        flat: bool,
    ) {
        self.starts(n);
        self.text("if let ");
        self.pattern(pattern);
        self.text(" = ");
        self.expr(&n.kids[0], 0, level);
        self.text(" ");
        self.block_as(then, level, tail, flat);
        if otherwise.kids.is_empty() && otherwise.end_comments.is_empty() {
            self.starts_whole(&n.kids[2]);
            return;
        }
        self.text(" else ");
        self.starts_whole(&n.kids[2]);
        // `else if`, in a block of its own in the tree.
        match only(otherwise) {
            Some(next) if next.kind == Kind::If => {
                self.starts(otherwise);
                self.if_parts(next, level, tail, flat);
            }
            Some(next) if one_pattern(next).is_some() => {
                self.starts(otherwise);
                self.match_(next, level, tail);
            }
            _ => self.block_as(otherwise, level, tail, flat),
        }
    }

    fn match_arms(&mut self, n: &Node, level: usize, tail: Tail) {
        self.starts(n);
        self.text("match ");
        self.expr(&n.kids[0], 0, level);
        self.text(" {");
        self.newline();
        for arm in &n.kids[1..] {
            self.comments(&arm.comments, level + 1);
            self.pad(level + 1);
            self.arm(arm, level + 1, tail);
            self.newline();
        }
        self.comments(&n.end_comments, level + 1);
        self.pad(level);
        self.text("}");
    }

    fn arm(&mut self, arm: &Node, level: usize, tail: Tail) {
        self.starts(arm);
        let Some(body) = arm.kids.last() else {
            return;
        };
        self.alternatives(crate::ast::patterns(arm));
        if let Some(guard) = crate::ast::guard(arm) {
            self.text(" if ");
            self.starts(guard);
            self.expr(&guard.kids[0], 0, level);
        }
        self.text(" => ");
        if let Some(n) = only(body).filter(|n| n.kind == Kind::If && is_short_part(n, 0)) {
            if self.fits(|p| p.if_parts(n, level, tail, true)) {
                self.starts(body);
                self.if_parts(n, level, tail, true);
                self.text(",");
                return;
            }
        }
        match bare_body(body, tail) {
            Some(only) => {
                self.starts(body);
                match returned(only, tail) {
                    Some(value) => {
                        self.starts(only);
                        self.expr(value, 0, level);
                    }
                    None => self.simple(only, level),
                }
                self.text(",");
            }
            None => self.block(body, level, tail),
        }
    }

    fn alternatives(&mut self, patterns: &[Node]) {
        for (i, p) in patterns.iter().enumerate() {
            if i > 0 {
                self.text(" | ");
            }
            self.pattern(p);
        }
    }

    fn pattern(&mut self, p: &Node) {
        self.starts(p);
        match p.kind {
            Kind::Bind => self.text(&p.val),
            Kind::OneOf => self.alternatives(&p.kids),
            Kind::Pattern if p.val == crate::ast::LIST => {
                self.text("[");
                self.separated(&p.kids, Self::pattern);
                self.text("]");
            }
            Kind::Pattern if crate::ast::named(p).is_some() => {
                self.pattern(&p.kids[0]);
                self.text(" @ ");
                let several = p.kids[1].kind == Kind::OneOf;
                self.text(if several { "(" } else { "" });
                self.pattern(&p.kids[1]);
                self.text(if several { ")" } else { "" });
            }
            Kind::Pattern if p.val == crate::ast::REST => {
                if let Some(name) = p.kids.first() {
                    self.text(&name.val);
                    self.text(" @ ");
                }
                self.text("..");
            }
            Kind::Pattern => {
                if !is_tuple(&p.val) || p.kids.is_empty() {
                    self.text(&p.val);
                }
                if p.kids.first().is_some_and(|k| k.kind == Kind::FieldInit) {
                    self.text(" { ");
                    self.separated(&p.kids, Self::field_pattern);
                    self.text(" }");
                } else if !p.kids.is_empty() {
                    self.text("(");
                    self.separated(&p.kids, Self::pattern);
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

    fn field_pattern(&mut self, f: &Node) {
        self.starts(f);
        let Some(p) = f.kids.first() else {
            return self.text(&f.val);
        };
        let (name, is_mut) = names::variable(&p.val);
        if p.kind == Kind::Bind && name == f.val {
            self.starts(p);
            return self.text(if is_mut { &p.val } else { &f.val });
        }
        self.text(&f.val);
        self.text(": ");
        self.pattern(p);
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
        let args: Vec<&Node> = args.iter().collect();
        self.list(["(", ")"], "", &args, level, |p, a, l| p.expr(a, 0, l));
    }

    /// Writes `format("{} of {}", a, b)` as `"{a} of {b}"`. False when some of the values are
    /// too long for that.
    fn filled_text(&mut self, n: &Node) -> bool {
        if n.val != "format" {
            return false;
        }
        let found = template::put_values_in(&n.val, &n.kids, |value| {
            let mut p = Printer::new(Mode::Write);
            p.expr(value, 0, 0);
            p.out
        });
        match found {
            Some((_, text, taken)) if taken.len() + 1 == n.kids.len() => {
                n.kids.iter().for_each(|k| self.starts_whole(k));
                self.text(&quoted(&text, '"'));
                true
            }
            _ => false,
        }
    }

    /// Writes the arguments of a function that takes a template with the short ones of the
    /// values in their places: `print("{} of {}", a, len(b))` is
    /// `print("{a} of {len(b)}")`. False when there are none.
    fn filled_in(&mut self, n: &Node, level: usize) -> bool {
        if let Some(values) = template::spread_out(&n.val, &n.kids) {
            self.arguments(values, level);
            if self.mode == Mode::Number {
                // The template is made from the first value on.
                n.kids[0].line.set(values[0].line.get());
            }
            return true;
        }
        let found = template::put_values_in(&n.val, &n.kids, |value| {
            let mut p = Printer::new(Mode::Write);
            p.expr(value, 0, 0);
            p.out
        });
        let Some((at, text, taken)) = found else {
            return false;
        };
        let is_taken = |i: &usize| taken.contains(i);
        let left: Vec<&Node> = (0..n.kids.len())
            .filter(|i| !is_taken(i))
            .map(|i| &n.kids[i])
            .collect();
        self.list(["(", ")"], "", &left, level, |p, a, l| {
            if !std::ptr::eq(a, &n.kids[at]) {
                return p.expr(a, 0, l);
            }
            p.text(&quoted(&text, '"'));
            taken.iter().for_each(|i| p.starts_whole(&n.kids[*i]));
        });
        true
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
            Kind::Str if template::filled(n).is_some() => {
                self.text(&quoted(&n.val, '"').replacen('{', "\\{", 1));
            }
            Kind::Str => self.text(&quoted(&n.val, '"')),
            Kind::Char => self.text(&quoted(&n.val, '\'')),
            Kind::Call if n.val.starts_with('.') => {
                // `v[a..b].sort()` changes the part where it is.
                let is_part = |k: &Node| k.kind == Kind::Index && k.kids[1].kind == Kind::Range;
                let first = match n.kids[0].kind {
                    Kind::Ref
                        if n.kids[0].val == "&mut"
                            && is_part(&n.kids[0].kids[0])
                            && crate::parser::is_for_part(&n.val[1..]) =>
                    {
                        &n.kids[0].kids[0]
                    }
                    _ => &n.kids[0],
                };
                self.expr(first, TIGHT, level);
                self.text(&n.val);
                self.arguments(&n.kids[1..], level);
            }
            Kind::Call => {
                if self.filled_text(n) {
                    return;
                }
                self.text(&n.val);
                if !self.filled_in(n, level) {
                    self.arguments(&n.kids, level);
                }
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
            Kind::As => {
                self.expr(&n.kids[0], UNARY, level);
                self.text(" as ");
                self.starts(&n.kids[1]);
                self.name(&n.kids[1]);
            }
            Kind::ArrayLit => {
                let values: Vec<&Node> = n.kids.iter().collect();
                self.list(["[", "]"], "", &values, level, |p, e, l| p.expr(e, 0, l));
            }
            Kind::ArrayRepeat => {
                self.text("[");
                self.expr(&n.kids[0], 0, level);
                self.text("; ");
                self.expr(&n.kids[1], 0, level);
                self.text("]");
            }
            Kind::StructLit if is_tuple(&n.val) => {
                let values: Vec<&Node> = n.kids.iter().collect();
                self.list(["(", ")"], "", &values, level, |p, part, l| {
                    p.starts(part);
                    p.expr(&part.kids[0], 0, l);
                });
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
                let fields: Vec<&Node> = n.kids.iter().collect();
                self.list(["{", "}"], " ", &fields, level, |p, f, l| {
                    p.field_init(f, l, several);
                });
            }
            Kind::Range => {
                let sign = if n.val.contains('=') { "..=" } else { ".." };
                let mut ends = n.kids.iter();
                if !n.val.starts_with('.') {
                    ends.next().into_iter().for_each(|e| self.expr(e, 1, level));
                }
                self.text(sign);
                ends.next().into_iter().for_each(|e| self.expr(e, 1, level));
            }
            Kind::Lambda => {
                let Some((body, params)) = n.kids.split_last() else {
                    return;
                };
                if n.val == "move" {
                    self.text("move ");
                }
                self.text("|");
                self.separated(params, |p, param| {
                    p.text(&param.val);
                    if let Some(ty) = param.kids.first() {
                        p.text(": ");
                        p.starts(ty);
                        p.text(&ty.val);
                    }
                });
                self.text("| ");
                if !body.val.is_empty() {
                    self.text(&format!("-> {} ", body.val));
                }
                match lambda_value(body) {
                    Some(value) => {
                        self.starts(body);
                        self.expr(value, 0, level);
                    }
                    None => self.block(body, level, Tail::Value),
                }
            }
            Kind::If => self.if_chain(n, level, Tail::Value),
            Kind::Match => self.match_(n, level, Tail::Value),
            Kind::Loop => {
                if !n.val.is_empty() {
                    self.text(&format!("'{}: ", n.val));
                }
                self.text("loop ");
                self.block(&n.kids[0], level, Tail::Nobody);
            }
            _ => self.text(&n.val),
        }
    }
}
