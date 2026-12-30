//! Patterns: what stands before the `=>` of an arm, and between `let` and `=`.

use crate::ast::{self, Kind, Node, LIST, PARTS, REST};
use crate::lexer::T;
use crate::types::{tuple_name, Ty, Whole};

use super::{habits, Parser, R};

/// What to write for a range that a pattern cannot be.
const OPEN: &str = "a range in a pattern says both of its ends; write the last number too, as in `100..=u8::MAX`, or `_` for whatever is left";
const NAMED: &str = "the ends of a range in a pattern are written as numbers, or as the least or greatest one of a kind such as `u8::MAX`; for others write a condition: `n if n >= LOW && n <= HIGH`";

impl Parser {
    /// `if cond` after the patterns of an arm.
    pub(super) fn guard(&mut self) -> R<Option<Node>> {
        let start = self.cur().start;
        if !self.eat(&T::If)? {
            return Ok(None);
        }
        let cond = self.expr(0)?;
        let span = self.span(start, cond.span.end);
        Ok(Some(Node::new(Kind::Guard, "", vec![cond]).at(span)))
    }

    /// `pattern | pattern`
    pub(super) fn patterns(&mut self) -> R<Vec<Node>> {
        self.eat(&T::Pipe)?;
        let mut all = vec![self.pattern()?];
        while self.eat(&T::Pipe)? {
            all.push(self.pattern()?);
        }
        self.without_ways(all)
    }

    pub(super) fn pattern(&mut self) -> R<Node> {
        let start = self.cur().start;
        self.skip_borrow()?;
        if *self.peek() == T::LParen {
            let mut n = self.tuple_pattern()?;
            if n.kind == Kind::Bind {
                n.kind = Kind::Pattern;
            }
            return Ok(n);
        }
        if *self.peek() == T::LBracket {
            return self.nested(Self::list_pattern);
        }
        if matches!(self.peek(), T::Ident(_)) && *self.peek2() == T::At {
            return self.named_pattern();
        }
        if matches!(self.peek(), T::Ident(_)) && !self.ends_a_range() {
            let (mut name, _, mut end) = self.path("a pattern")?;
            if let (Some((Ty::Named(own, _), _)), Some(rest)) =
                (&self.of_type, name.strip_prefix("Self::"))
            {
                name = format!("{own}::{rest}");
            }
            if let (Some((Ty::Named(own, _), _)), "Self") = (&self.of_type, name.as_str()) {
                name = own.to_string();
            }
            if let Some(whole) = self.opened.get(&name) {
                name = whole.clone();
            }
            let mut binds = Vec::new();
            if *self.peek() == T::LBrace && !self.header {
                self.bump()?;
                end = self.list(&T::RBrace, |p| {
                    binds.push(p.field_pattern()?);
                    Ok(())
                })?;
            }
            // `Shape::Path(..)`, whatever it holds.
            let after = |i: usize| self.toks.get(self.pos + i).map(|t| &t.t);
            let has_rest = after(1) == Some(&T::DotDot) && after(2) == Some(&T::RParen);
            if *self.peek() == T::LParen && has_rest {
                self.bump()?;
                self.bump()?;
                end = self.bump()?.2;
            } else if self.eat(&T::LParen)? {
                (binds, end) = self.parts()?;
            }
            let name = habits::variant(&name);
            return Ok(Node::new(Kind::Pattern, name, binds).at(self.span(start, end)));
        }
        let (mut from, kind) = self.literal()?;
        let is_open = *self.peek() == T::DotDot;
        if !is_open && *self.peek() != T::DotDotEq {
            say_kind(&mut from, kind);
            return Ok(from);
        }
        self.bump()?;
        if matches!(
            self.peek(),
            T::FatArrow | T::Pipe | T::Comma | T::RParen | T::If
        ) {
            return self.err("E0002", OPEN.to_string());
        }
        let (mut to, kind_of_end) = self.literal()?;
        if is_open {
            // `1..5` is `1..=4`.
            let last = to.val.parse::<i64>().ok().filter(|_| to.kind == Kind::Int);
            let Some(last) = last.and_then(|n| n.checked_sub(1)).filter(|n| *n >= 0) else {
                return self.err(
                    "E0002",
                    "a range in a pattern includes its end; write `a..=b`".to_string(),
                );
            };
            to.val = last.to_string();
        }
        say_kind(&mut from, kind);
        say_kind(&mut to, kind_of_end);
        let end = to.span.end;
        Ok(Node::new(Kind::RangePattern, "", vec![from, to]).at(self.span(start, end)))
    }

    /// `name`, `name: pattern` or `..` between the braces of a pattern.
    fn field_pattern(&mut self) -> R<Node> {
        let start = self.cur().start;
        if self.eat(&T::DotDot)? {
            let span = self.span(start, self.last_end);
            return Ok(Node::new(Kind::FieldInit, "..", vec![]).at(span));
        }
        self.skip_borrow()?;
        let mutable = self.eat(&T::Mut)?;
        let (name, _, _) = self.ident("a field name")?;
        let pattern = if self.eat(&T::Colon)? {
            self.inner_pattern()?
        } else {
            let own = match mutable {
                true => format!("mut {name}"),
                false => name.clone(),
            };
            Node::new(Kind::Bind, own, vec![]).at(self.span(start, self.last_end))
        };
        let span = self.span(start, self.last_end);
        Ok(Node::new(Kind::FieldInit, name, vec![pattern]).at(span))
    }

    /// What stands inside of a pattern: a variable, or another pattern.
    pub(super) fn inner_pattern(&mut self) -> R<Node> {
        self.nested(|p| {
            let start = p.cur().start;
            let first = p.one_inner_pattern()?;
            if *p.peek() != T::Pipe {
                return Ok(first);
            }
            let mut all = vec![first];
            while p.eat(&T::Pipe)? {
                all.push(p.one_inner_pattern()?);
            }
            Ok(Node::new(Kind::OneOf, "", all).at(p.span(start, p.last_end)))
        })
    }

    /// `[]`, `[a, "b"]`, `[first, .., last]` or `[first, rest @ ..]`
    fn list_pattern(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::LBracket)?;
        let mut parts = Vec::new();
        let end = self.in_header(false, |p| {
            p.list(&T::RBracket, |p| {
                parts.push(p.element_pattern()?);
                Ok(())
            })
        })?;
        self.has_one_rest(&parts)?;
        Ok(Node::new(Kind::Pattern, LIST, parts).at(self.span(start, end)))
    }

    fn has_one_rest(&self, parts: &[Node]) -> R<()> {
        if parts.iter().filter(|p| ast::is_rest(p)).count() > 1 {
            let msg = "`..` stands for all that is in between, so there is one of them at most";
            return self.err("E0002", msg.to_string());
        }
        Ok(())
    }

    /// Whether the token `i` places from here is a `..` that stands for what is left out, and is
    /// no range.
    fn is_rest_at(&self, i: usize) -> bool {
        let at = |i: usize| self.toks.get(self.pos + i).map(|t| &t.t);
        at(i) == Some(&T::DotDot) && matches!(at(i + 1), Some(T::Comma | T::RParen | T::RBracket))
    }

    /// The patterns for the values of a tuple or a variant, up to the `)`, with a `..` for those
    /// that are left out.
    fn parts(&mut self) -> R<(Vec<Node>, u32)> {
        let mut parts = Vec::new();
        let end = self.in_header(false, |p| {
            p.list(&T::RParen, |p| {
                if p.is_rest_at(0) {
                    let (_, start, end) = p.bump()?;
                    parts.push(Node::new(Kind::Pattern, REST, vec![]).at(p.span(start, end)));
                    return Ok(());
                }
                parts.push(p.inner_pattern()?);
                Ok(())
            })
        })?;
        self.has_one_rest(&parts)?;
        Ok((parts, end))
    }

    fn element_pattern(&mut self) -> R<Node> {
        self.skip_borrow()?;
        let start = self.cur().start;
        let names_rest = *self.peek2() == T::At && self.is_rest_at(2);
        let mut name = Vec::new();
        if matches!(self.peek(), T::Ident(_)) && names_rest {
            let (own, from, to) = self.ident("a variable name")?;
            name.push(Node::new(Kind::Bind, own, vec![]).at(self.span(from, to)));
            self.bump()?;
        }
        if !self.is_rest_at(0) {
            return self.inner_pattern();
        }
        let (_, _, end) = self.bump()?;
        Ok(Node::new(Kind::Pattern, REST, name).at(self.span(start, end)))
    }

    /// `n @ 1..=9`: a name for what the pattern after it fits.
    fn named_pattern(&mut self) -> R<Node> {
        let start = self.cur().start;
        let mutable = self.eat(&T::Mut)?;
        let (mut name, _, end) = self.ident("a variable name")?;
        if mutable {
            name.insert_str(0, "mut ");
        }
        let name = Node::new(Kind::Bind, name, vec![]).at(self.span(start, end));
        self.expect(T::At)?;
        // `n @ 1 | 2` are two patterns, and only the first one has the name.
        let what = self.nested(Self::one_inner_pattern)?;
        let span = self.span(start, self.last_end);
        Ok(Node::new(Kind::Pattern, ast::NAMED, vec![name, what]).at(span))
    }

    fn one_inner_pattern(&mut self) -> R<Node> {
        self.skip_borrow()?;
        let start = self.cur().start;
        let after = |i: usize| self.toks.get(self.pos + i).map(|t| &t.t);
        if *self.peek() == T::Mut && after(2) == Some(&T::At) {
            return self.named_pattern();
        }
        let mutable = self.eat(&T::Mut)?;
        // What starts with a capital letter is a constant or a variant.
        let is_name = |w: &str| {
            w.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
                && !w.contains([':', '.'])
                && !crate::ast::is_known_variant(w)
        };
        match self.peek() {
            T::LParen => self.tuple_pattern(),
            T::Ident(_) if *self.peek2() == T::At => self.named_pattern(),
            T::Ident(w) if mutable || is_name(w) && *self.peek2() != T::LParen => {
                let (name, _, end) = self.ident("a variable name")?;
                let name = match mutable {
                    true => format!("mut {name}"),
                    false => name,
                };
                Ok(Node::new(Kind::Bind, name, vec![]).at(self.span(start, end)))
            }
            _ => self.pattern(),
        }
    }

    /// `(a, b)`: names for the parts of a tuple, as one text, or patterns for them.
    pub(super) fn tuple_pattern(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::LParen)?;
        let (mut parts, end) = self.parts()?;
        let span = self.span(start, end);
        // `Err(())`: there is nothing to look at.
        if parts.is_empty() {
            return Ok(Node::new(Kind::Bind, "_", vec![]).at(span));
        }
        if parts.iter().any(ast::is_rest) {
            return Ok(Node::new(Kind::Pattern, PARTS, parts).at(span));
        }
        // Parentheses around one pattern.
        if parts.len() == 1 {
            return Ok(parts.swap_remove(0).at(span));
        }
        let Some(name) = tuple_name(parts.len()) else {
            return self.err("E0002", super::tuple_size(parts.len()));
        };
        if parts.iter().all(|p| p.kind == Kind::Bind) {
            let names: Vec<&str> = parts.iter().map(|p| p.val.as_str()).collect();
            let names = format!("({})", names.join(", "));
            return Ok(Node::new(Kind::Bind, names, vec![]).at(span));
        }
        Ok(Node::new(Kind::Pattern, name, parts).at(span))
    }

    /// Whether a name comes next that is the first end of a range, as in `i16::MIN..=-1`.
    fn ends_a_range(&self) -> bool {
        matches!(self.peek2(), T::DotDot | T::DotDotEq)
    }

    /// `u8::MAX` as an end of a range in a pattern: the number it is, with its kind.
    fn named_end(&mut self, name: &str) -> R<(Node, Option<&'static str>)> {
        let of_kind = name.rsplit_once("::").and_then(|(owner, end)| {
            let owner = owner.rsplit("::").next().unwrap_or(owner);
            let kind = match owner {
                "i64" | "isize" => return Some(("i64", (i64::MIN, i64::MAX), end)),
                _ => Whole::of_name(owner).filter(|kind| kind.bits() < 64)?,
            };
            let all = 1i64 << kind.bits();
            let (least, above) = match kind.is_signed() {
                true => (-all / 2, all / 2),
                false => (0, all),
            };
            Some((kind.name(), (least, above - 1), end))
        });
        let (kind, value) = match of_kind {
            Some((kind, (least, _), "MIN")) => (kind, least),
            Some((kind, (_, greatest), "MAX")) => (kind, greatest),
            _ => return self.err("E0002", NAMED.to_string()),
        };
        let (_, start, end) = self.bump()?;
        let span = self.span(start, end);
        let digits = Node::new(Kind::Int, value.unsigned_abs().to_string(), vec![]).at(span);
        let number = match value < 0 {
            true => Node::new(Kind::Unary, "-", vec![digits]).at(span),
            false => digits,
        };
        Ok((number, Some(kind)))
    }

    /// A literal in a pattern, and the kind that is written behind a whole number.
    fn literal(&mut self) -> R<(Node, Option<&'static str>)> {
        if let T::Ident(name) = self.peek() {
            let name = name.clone();
            return self.named_end(&name);
        }
        let start = self.cur().start;
        let negative = self.eat(&T::Minus)?;
        self.negated = negative;
        let mut kind = None;
        if let T::Typed(number) = self.peek() {
            kind = Some(number.1).filter(|k| !matches!(*k, "f32" | "big"));
            let digits = T::Int(number.0.clone());
            self.toks[self.pos].t = digits;
        }
        let fits = match self.peek() {
            T::Int(_) => true,
            T::Char(_) | T::Str(_) | T::Plain(_) | T::True | T::False => !negative,
            _ => false,
        };
        if !fits {
            return self.err(
                "E0002",
                format!(
                    "expected a pattern (a variant, a number, a character, a string or `_`), found {}",
                    self.peek().describe()
                ),
            );
        }
        if let T::Str(text) | T::Plain(text) = self.peek() {
            // Braces are only braces here.
            let text = Node::new(Kind::Str, text.clone(), vec![]);
            let (_, start, end) = self.bump()?;
            return Ok((text.at(self.span(start, end)), None));
        }
        let n = self.primary()?;
        if !negative {
            return Ok((n, kind));
        }
        let end = n.span.end;
        let negative = Node::new(Kind::Unary, "-", vec![n]).at(self.span(start, end));
        Ok((negative, kind))
    }
}

/// Keeps the kind of a number in a pattern, which says what a value is that was read:
/// `Ok(1..=100u8)`. The call that says it elsewhere would be another pattern here.
fn say_kind(n: &mut Node, kind: Option<&str>) {
    let number = match n.kind {
        Kind::Unary => &mut n.kids[0],
        _ => n,
    };
    if let (Kind::Int, Some(kind)) = (number.kind, kind) {
        number.val.push_str(kind);
    }
}
