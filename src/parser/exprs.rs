//! Expressions.

use crate::ast::{Kind, Node, Span};
use crate::lexer::{SyntaxError, T};
use crate::names;
use crate::template;
use crate::traits::library_name;
use crate::types::{tuple_name, Ty};

use super::items::owner_name;
use super::macros::macro_name;
use super::traits::OF_INPUT;
use super::{changes, elements, habits, said, sockets, Parser, MAX_HEIGHT, R};

/// Binding strength of unary operators, above every binary one.
pub(crate) const UNARY: u8 = 11;

/// Binding strength of a binary operator; all of them are left-associative.
pub(crate) fn binary_strength(op: &str) -> u8 {
    match op {
        "||" => 1,
        "&&" => 2,
        "==" | "!=" => 3,
        "<" | "<=" | ">" | ">=" => 4,
        "|" => 5,
        "^" => 6,
        "&" => 7,
        "<<" | ">>" => 8,
        "+" | "-" => 9,
        _ => 10,
    }
}

pub(super) fn binary_operator(t: &T) -> Option<&'static str> {
    Some(match t {
        T::OrOr => "||",
        T::AndAnd => "&&",
        T::EqEq => "==",
        T::NotEq => "!=",
        T::Lt => "<",
        T::Le => "<=",
        T::Gt => ">",
        T::Ge => ">=",
        T::Pipe => "|",
        T::Caret => "^",
        T::Amp => "&",
        T::Shl => "<<",
        T::Shr => ">>",
        T::Plus => "+",
        T::Minus => "-",
        T::Star => "*",
        T::Slash => "/",
        T::Percent => "%",
        _ => return None,
    })
}

const NO_LENGTH: &str =
    "an array is a list here, so this does not say how many elements it has; write them, as in `[0; 4]`";

const CALLED_BY_NAME: &str =
    "only a name can be called; bind the function to a variable first, as in `let f = x.f; f(1)`";

fn is_number(ty: Ty) -> bool {
    ty.is_whole() || ty.has_point() || ty.is_wide() || ty == Ty::Char
}

/// Whether a function gives what its type begins with: `Default::default`.
fn gives_empty(n: &Node) -> bool {
    let body = n.kids.last().and_then(|body| body.kids.last());
    n.kind == Kind::Lambda && body.is_some_and(|b| b.kind == Kind::Call && b.val == "empty")
}

/// Whether one of the patterns fits the value: a `match` that gives a `bool`.
pub(super) fn fits(value: Node, patterns: Vec<Node>, span: Span) -> Node {
    let says = |value: &str| {
        let value = Node::new(Kind::Bool, value, vec![]).at(span);
        Node::new(Kind::Block, "", vec![value]).at(span)
    };
    let mut arm = Vec::with_capacity(patterns.len() + 1);
    for mut p in patterns {
        match p.kind {
            // Alternatives stand side by side in an arm.
            Kind::OneOf => arm.append(&mut p.kids),
            Kind::Bind => arm.push(Node {
                kind: Kind::Pattern,
                ..p
            }),
            _ => arm.push(p),
        }
    }
    arm.push(says("true"));
    let any = Node::new(Kind::Pattern, "_", vec![]).at(span);
    let arms = vec![
        value,
        Node::new(Kind::Arm, "", arm).at(span),
        Node::new(Kind::Arm, "", vec![any, says("false")]).at(span),
    ];
    Node::new(Kind::Match, "", arms).at(span)
}

/// The tuple of these values, or how many there are when that is no good.
pub(super) fn tuple(values: Vec<Node>) -> Result<Node, usize> {
    let name = tuple_name(values.len()).ok_or(values.len())?;
    let part = |(i, value): (usize, Node)| {
        let span = value.span;
        Node::new(Kind::FieldInit, i.to_string(), vec![value]).at(span)
    };
    let parts = values.into_iter().enumerate().map(part).collect();
    Ok(Node::new(Kind::StructLit, name, parts))
}

/// One more than the greatest `i64`, and how it is written so that nothing else is seen in it.
const PAST_I64: &str = "9223372036854775808";
const PAST_I64_HEX: &str = "0x8000000000000000";

impl Parser {
    /// Precedence climbing.
    pub(super) fn expr(&mut self, min: u8) -> R<Node> {
        let mut lhs = self.converted()?;
        while let Some(op) = binary_operator(self.peek()) {
            let strength = binary_strength(op);
            if strength < min {
                break;
            }
            let (_, _, end) = self.bump()?;
            // `i++` and `i--`, which nothing can follow that would make sense of them.
            let twice = matches!(op, "+" | "-")
                && binary_operator(self.peek()) == Some(op)
                && self.cur().start == end
                && matches!(self.peek2(), T::Semi | T::RParen | T::RBrace | T::LBrace);
            if twice {
                let msg =
                    format!("there is no `{op}{op}`; write `x {op}= 1` as a statement of its own");
                return self.err("E0002", msg);
            }
            let rhs = self.expr(strength + 1)?;
            let span = self.span(lhs.span.start, rhs.span.end);
            let [left, right] = [lhs, rhs].map(|side| self.unstarred(habits::looked_at(side)));
            let sides = habits::sides(op, left, right);
            lhs = Node::new(Kind::Binary, op, sides).at(span);
            if lhs.height > MAX_HEIGHT {
                return self.too_deep();
            }
        }
        Ok(lhs)
    }

    /// An expression, or a range `a..b`, `a..=b`, `a..`, `..b`, `..=b`.
    pub(super) fn ranged(&mut self) -> R<Node> {
        let start = self.cur().start;
        let is_range = |t: &T| matches!(t, T::DotDot | T::DotDotEq);
        let from = match is_range(self.peek()) {
            true => None,
            false => Some(self.expr(0)?),
        };
        if !is_range(self.peek()) {
            return match from {
                Some(value) => Ok(value),
                None => self.err("E0002", "expected an expression".to_string()),
            };
        }
        let with_end = *self.peek() == T::DotDotEq;
        self.bump()?;
        let is_open = matches!(
            self.peek(),
            T::RParen | T::RBracket | T::RBrace | T::Comma | T::Semi | T::Eof
        );
        let to = match is_open && !with_end {
            true => None,
            false => Some(self.expr(0)?),
        };
        let val = match (&from, with_end, &to) {
            (Some(_), false, Some(_)) => "a..b",
            (Some(_), true, _) => "a..=b",
            (Some(_), false, None) => "a..",
            (None, false, Some(_)) => "..b",
            (None, true, _) => "..=b",
            (None, false, None) if matches!(self.peek(), T::RParen | T::Comma) => "..",
            (None, false, None) => {
                return self.err(
                    "E0002",
                    "a range has a start or an end; all of a list is the list itself".to_string(),
                )
            }
        };
        let kids: Vec<Node> = from.into_iter().chain(to).collect();
        Ok(Node::new(Kind::Range, val, kids).at(self.span(start, self.last_end)))
    }

    /// A value followed by any number of `as type`, which bind weaker than what stands
    /// before the value: `-x as f64` converts `-x`.
    fn converted(&mut self) -> R<Node> {
        let mut n = self.unary()?;
        while matches!(self.peek(), T::Ident(w) if w == "as") {
            self.bump()?;
            n = self.conversion(n)?;
            if n.height > MAX_HEIGHT {
                return self.too_deep();
            }
        }
        Ok(n)
    }

    pub(super) fn unary(&mut self) -> R<Node> {
        self.nested(Self::unary_inner)
    }

    fn unary_inner(&mut self) -> R<Node> {
        let start = self.cur().start;
        match self.peek() {
            T::Amp => {
                self.bump()?;
                let val = if self.eat(&T::Mut)? { "&mut" } else { "&" };
                let target = self.unary()?;
                let span = self.span(start, target.span.end);
                Ok(Node::new(Kind::Ref, val, vec![target]).at(span))
            }
            // `&&*x` looks at what looks at it, which says no more than one of them.
            T::AndAnd => {
                self.bump()?;
                self.eat(&T::Mut)?;
                let target = self.unary()?;
                let span = self.span(start, target.span.end);
                Ok(Node::new(Kind::Ref, "&", vec![target]).at(span))
            }
            T::Star => self.star(start),
            T::Minus | T::Bang => {
                let op = if *self.peek() == T::Minus { "-" } else { "!" };
                self.bump()?;
                if let Some(number) = self.negative_of_kind(op, start)? {
                    return Ok(number);
                }
                self.negated = op == "-" && matches!(self.peek(), T::Int(_));
                let operand = self.unary()?;
                let span = self.span(start, operand.span.end);
                Ok(Node::new(Kind::Unary, op, vec![operand]).at(span))
            }
            _ => self.postfix(),
        }
    }

    /// `-128i8`, read after its `-`: the sign belongs to the number, whose kind has no `128`.
    /// Before a `.` it does not: `-1i8.abs()` is `-(1i8.abs())`.
    fn negative_of_kind(&mut self, op: &str, start: u32) -> R<Option<Node>> {
        let T::Typed(number) = self.peek() else {
            return Ok(None);
        };
        let (digits, of_type) = (number.0.clone(), number.1);
        let is_signed = matches!(of_type, "i8" | "i16" | "i32");
        if op != "-" || !is_signed || *self.peek2() == T::Dot {
            return Ok(None);
        }
        let Some(function) = habits::converts_to(of_type) else {
            return Ok(None);
        };
        let (_, from, end) = self.bump()?;
        let number = Node::new(Kind::Int, digits, vec![]).at(self.span(from, end));
        let span = self.span(start, end);
        let negative = Node::new(Kind::Unary, "-", vec![number]).at(span);
        Ok(Some(
            Node::new(Kind::Call, function, vec![negative]).at(span),
        ))
    }

    /// Whether a function of the program that returns a `&mut`, or one like `get_mut`, is
    /// called for the value.
    pub(super) fn gives_place(&self, n: &Node) -> bool {
        let own = n.val.rsplit(['.', ':']).next().unwrap_or(&n.val);
        match n.kind {
            // A lock that is held stands for the value itself.
            Kind::Call if own.ends_with("borrow_mut") => false,
            Kind::Call => {
                own.ends_with("_mut")
                    || self.lenders.iter().any(|l| l == own)
                    || n.val.starts_with('.') && self.gives_place(&n.kids[0])
            }
            Kind::Try => self.gives_place(&n.kids[0]),
            _ => false,
        }
    }

    /// A value followed by any number of `.field`, `.function(..)`, `[index]` and `?`.
    fn postfix(&mut self) -> R<Node> {
        let n = self.primary()?;
        self.postfix_of(n)
    }

    /// The same after a value that was read already.
    pub(super) fn postfix_of(&mut self, n: Node) -> R<Node> {
        let mut n = n;
        loop {
            let start = n.span.start;
            // `(*shared).clone()` is a copy of the value and no other owner of it.
            let is_copy = self.keeps_stars
                && *self.peek() == T::Dot
                && matches!(self.peek2(), T::Ident(w) if w == "clone");
            let is_place = matches!(self.peek(), T::Dot | T::LBracket);
            if is_place && !is_copy && !self.star_counts(&n) {
                n = self.unstarred(n);
            }
            n = match self.peek() {
                T::LBracket if *self.peek2() == T::DotDot && self.is_all() => {
                    // `v[..]` is all of it.
                    for _ in 0..3 {
                        self.bump()?;
                    }
                    n
                }
                T::LBracket => {
                    self.bump()?;
                    let index = self.in_header(false, Self::ranged)?;
                    let (_, end) = self.expect(T::RBracket)?;
                    let span = self.span(start, end);
                    let is_byte = match n.kind {
                        Kind::Call => n.val == ".bytes",
                        Kind::Var => self.seen_as_bytes.contains(&n.val),
                        _ => false,
                    };
                    let found = habits::element(n, index).at(span);
                    match is_byte && found.kids[1].kind != Kind::Range {
                        // One of the bytes of a text, as Rust has them: a `u8`.
                        true => Node::new(Kind::Call, "to_u8", vec![found]).at(span),
                        false => found,
                    }
                }
                T::Question => {
                    let (_, _, end) = self.bump()?;
                    let value = habits::as_option(n);
                    match habits::writes(&value) {
                        true => value,
                        false => Node::new(Kind::Try, "", vec![value]).at(self.span(start, end)),
                    }
                }
                T::Dot => {
                    let starts_over = self.iter_until == self.last_end;
                    let goes_on = self.chain_until == self.last_end;
                    self.bump()?;
                    let (path, _, end) = match self.peek() {
                        // Part of a tuple, with a space before its number.
                        T::Int(_) | T::Float(_) => match self.bump()? {
                            (T::Int(path) | T::Float(path), start, end) => (path, start, end),
                            _ => return self.err("E0002", "expected a field".to_string()),
                        },
                        _ => self.path("a field or a function")?,
                    };
                    self.asks_for_text(&path)?;
                    let types = self.turbofish()?;
                    if *self.peek() == T::LParen {
                        self.starts_over = starts_over;
                        if goes_on {
                            self.chain_until = 0;
                        }
                        self.method(n, &path, &types, end)?
                    } else {
                        let span = self.span(start, end);
                        field(n, &path).at(span)
                    }
                }
                T::LParen
                    if matches!(n.kind, Kind::Index | Kind::Field | Kind::Call | Kind::Var) =>
                {
                    self.called_value(n)?
                }
                _ => return Ok(n),
            };
            if n.height > MAX_HEIGHT {
                return self.too_deep();
            }
        }
    }

    /// `(self.f)(x)`: a value that is a function gets a name, by which it is called.
    fn called_value(&mut self, f: Node) -> R<Node> {
        let start = f.span.start;
        let mut args = Vec::new();
        let end = self.arguments(&mut args)?;
        let span = self.span(start, end);
        if f.kind == Kind::Var && !f.val.contains(['.', ':']) {
            return Ok(Node::new(Kind::Call, f.val, args).at(span));
        }
        let call = Node::new(Kind::Call, "callee", args).at(span);
        let body = Node::new(Kind::Block, "", vec![call]).at(span);
        let name = Node::new(Kind::Pattern, "callee", vec![]).at(span);
        let arm = Node::new(Kind::Arm, "", vec![name, body]).at(span);
        self.tails = true;
        Ok(Node::new(Kind::Match, "", vec![f, arm]).at(span))
    }

    /// `x as Box<dyn Shape>`. One that is only lent becomes what its place calls for by itself.
    fn conversion_of_object(&mut self, value: Node) -> R<Node> {
        let ty = self.type_value()?;
        let span = self.span(value.span.start, self.last_end);
        let is_shared = matches!(ty, Ty::Named("arc" | "weak", [of]) if of.is_known_by_trait());
        if !matches!(ty, Ty::Dyn(..)) && !is_shared {
            return Ok(value);
        }
        let to = Node::new(Kind::Type, ty.name(), vec![]).at(span);
        to.ty.set(ty);
        Ok(Node::new(Kind::As, "", vec![value, to]).at(span))
    }

    /// `x as f64` is `to_f64(x)`.
    fn conversion(&mut self, value: Node) -> R<Node> {
        let is_object = match self.peek() {
            T::Amp | T::LParen | T::Fn => true,
            // `Box::new(x) as _`: whatever its place calls for.
            T::Ident(w) if w == "_" => {
                self.bump()?;
                return Ok(value);
            }
            // `type BoxError = Box<dyn Error>;`
            T::Ident(w) if self.aliased(w, &[]).is_some_and(|ty| !is_number(ty)) => true,
            T::Ident(w) => {
                let last = w.rsplit("::").next().unwrap_or(w);
                let is_handle = matches!(last, "Box" | "Rc" | "Arc" | "Weak" | "arc" | "weak");
                w == "dyn" || is_handle && *self.peek2() == T::Lt
            }
            _ => false,
        };
        if is_object {
            return self.conversion_of_object(value);
        }
        let (name, s, e) = self.path("a type")?;
        let span = self.span(value.span.start, e);
        // `type Word = u64;`
        let other = self.aliased(&name, &[]).map(|ty| ty.name());
        let Some(function) = habits::converts_to(other.as_ref().unwrap_or(&name)) else {
            return Err(SyntaxError {
                code: "E0002",
                msg: format!("cannot convert to `{name}`: that is no type of numbers"),
                start: s,
                end: e,
            });
        };
        Ok(Node::new(Kind::Call, function, vec![value]).at(span))
    }

    /// `receiver.path(args)`: the last part of the path is the function, the parts
    /// before it are fields.
    fn method(&mut self, receiver: Node, path: &str, types: &[Ty], end: u32) -> R<Node> {
        let (receiver, name) = match path.rsplit_once('.') {
            Some((fields, name)) => {
                let span = self.span(receiver.span.start, end);
                (field(receiver, fields).at(span), name)
            }
            None => (receiver, path),
        };
        if name.starts_with(|c: char| c.is_ascii_digit()) {
            return self.err("E0009", CALLED_BY_NAME.to_string());
        }
        let start = receiver.span.start;
        self.note_chain(name, start);
        let mut kids = vec![receiver];
        let wants_option = matches!(name, "and_then" | "filter_map");
        let around = std::mem::replace(&mut self.gives_to_option, wants_option);
        // Neither is what says how this call begins.
        let starts_over = std::mem::take(&mut self.starts_over);
        // What stands in the arguments is no part of this chain.
        let goes_on = std::mem::replace(&mut self.chain_until, u32::MAX) == 0;
        self.for_thread = name == "spawn";
        let end = self.arguments(&mut kids);
        self.for_thread = false;
        self.gives_to_option = around;
        self.starts_over = starts_over;
        let end = end?;
        kids = match self.asked_for_type(name, kids, types) {
            Ok(asked) => return Ok(asked.at(self.span(start, end))),
            Err(kids) => kids,
        };
        let is_place = matches!(kids[0].kind, Kind::Var | Kind::Field | Kind::Index);
        let says_own = kids.len() == 1 && self.beside.says.iter().any(|s| s == name);
        if is_place && kids.len() == 1 && habits::only_looks(name) && !says_own {
            self.lent_until = end;
        }
        // `x.iter().next()` is the first one every time, and leaves `x` as it is.
        let begins_here = std::mem::take(&mut self.starts_over);
        let starts_over = begins_here && kids.len() == 1;
        let name = match name {
            "next" if starts_over => "first",
            "next_back" if starts_over => "last",
            name => name,
        };
        // The rest goes on from its end, which a list of what is left does not say.
        let goes_on_after = |n: &Node| {
            let is_lent = n.kind == Kind::Ref && n.val == "&mut" && habits::is_place(&n.kids[0]);
            is_lent || n.kind == Kind::Call && n.val == ".by_ref"
        };
        if name == "rev" && kids.len() == 1 && goes_on_after(&kids[0]) {
            let msg = "`rev` takes all values out of an iterator here, also those that nobody asks for; take them from its end with `next_back()`, or go through a copy: `it.clone().rev()`";
            return self.err("E0002", msg.to_string());
        }
        if name == "lines" && kids[0].kind == Kind::Call && kids[0].val == ".by_ref" {
            let msg = "`lines` reads all there is at once, and `by_ref` says that something goes on after it; read the lines that are wanted one by one, `input.read_line(&mut line)?`, or give all lines a name, `let mut lines = input.lines();`, and take from them";
            return self.err("E0002", msg.to_string());
        }
        let is_asked = kids[0].kind == Kind::Var && self.is_asked(&kids[0].val);
        if is_asked && habits::stops(name) {
            let span = kids[0].span;
            let it = kids.remove(0);
            kids.insert(0, habits::call(".by_ref", vec![it]).at(span));
        }
        let name = match is_asked {
            true => habits::taking(name, kids.len()),
            false => name,
        };
        // Each of these calls `clone` for every element, or for the one that is there.
        let name = match (name, &mut kids[..]) {
            // In the canonical text `to_vec` is what `collect` was.
            ("cloned", [_]) if self.beside.copies => {
                kids.push(habits::cloner(self.span(start, end)));
                "map"
            }
            ("to_vec", [_]) if self.is_rust => {
                kids.push(habits::cloner(self.span(start, end)));
                "map"
            }
            ("extend_from_slice", [_, more]) if self.beside.copies => {
                let span = more.span;
                let list = std::mem::replace(more, Node::new(Kind::Block, "", vec![]));
                let kids = vec![habits::looked_at(list), habits::cloner(span)];
                let copies = Node::new(Kind::Call, ".map", kids).at(span);
                *more = Node::new(Kind::Call, ".to_vec", vec![copies]).at(span);
                "extend"
            }
            // `all.extend(more.iter().cloned())`
            ("extend", [_, more])
                if self.beside.copies && more.val == ".map" && more.kids.len() == 2 =>
            {
                let span = more.span;
                let copies = std::mem::replace(more, Node::new(Kind::Block, "", vec![]));
                *more = Node::new(Kind::Call, ".to_vec", vec![copies]).at(span);
                "extend"
            }
            _ => name,
        };
        let is_same = begins_here && matches!(name, "copied" | "cloned");
        if kids.len() == 1 && (is_same || matches!(name, "iter" | "into_iter")) {
            self.iter_until = end;
            self.iter_lends = name == "iter";
        }
        if begins_here && self.iter_lends && kids.len() == 1 && name == "enumerate" {
            self.counted_until = end;
        }
        let only_seen = matches!(name, "iter" | "as_ref" | "as_deref");
        if only_seen && kids.len() == 1 && self.beside.ends {
            self.seen_until = end;
        }
        if name == "iter" && kids.len() == 1 {
            self.looked_until = end;
        }
        // Rust goes through what is only looked at by the position, and asks the first side for
        // no more values than the second one has.
        if let ("zip", [_, other]) = (name, &mut kids[..]) {
            let is_made = matches!(other.kind, Kind::Call | Kind::ArrayLit | Kind::ArrayRepeat);
            if is_made && self.toks[self.pos - 2].end == self.looked_until {
                let span = other.span;
                let list = std::mem::replace(other, Node::new(Kind::Block, "", vec![]));
                *other = Node::new(Kind::Ref, "&", vec![list]).at(span);
            }
        }
        // The other list is gone then as well.
        if let ("zip" | "chain", true, [_, other]) = (name, self.beside.ends, &mut kids[..]) {
            let is_seen = self.toks[self.pos - 2].end == self.seen_until;
            if habits::is_place(other) {
                let span = other.span;
                let list = std::mem::replace(other, Node::new(Kind::Block, "", vec![]));
                let (kind, how) = match is_seen {
                    true => (Kind::Ref, "&"),
                    false => (Kind::Call, crate::ast::ONE_BY_ONE),
                };
                *other = Node::new(kind, how, vec![list]).at(span);
            }
        }
        Self::without_orders(&mut kids);
        self.bounds_for(name, &mut kids);
        if self.beside.leads && name == "drain" {
            Self::all_of_lead(&mut kids);
        }
        let kids = match self.of_hasher_or_range(name, kids) {
            Ok(done) => return Ok(done.at(self.span(start, end))),
            Err(kids) => kids,
        };
        let mut kids = kids;
        self.one_after_the_other(name, &mut kids);
        // Rust gives an `Option` there.
        let of_own = self.beside.next && habits::is_made(&kids[0]);
        let name = match goes_on || of_own {
            true => habits::of_rust(name, kids.len()),
            false => name,
        };
        let begins = matches!(name, "iter" | "into_iter") && kids.len() == 1;
        self.chain_until = if goes_on || begins { end } else { u32::MAX };
        let wanted = match (types, self.wanted_here()) {
            ([], Some(ty)) if name == "collect" => vec![ty],
            _ => types.to_vec(),
        };
        let two_kinds = match name {
            "unzip" | "partition" => habits::two_kinds(name, types, self.wanted_here()),
            _ => None,
        };
        if let ("collect", [to], [list]) = (name, types, &mut kids[..]) {
            said::collected(list, *to);
        }
        // A function `iter` of the program can be meant.
        let calls_own = name == "iter" && kids.len() == 1 && self.beside.iter;
        // What `FromIterator` says about a type of the program.
        let made_as = match types {
            [Ty::Named(own, _)] if name == "collect" && self.declares(own) => {
                Some(format!("{own}::from_iter"))
            }
            // And what `Sum` does.
            [Ty::Named(own, _)] if matches!(name, "sum" | "product") && self.declares(own) => {
                Some(format!("{own}::{name}"))
            }
            _ => None,
        };
        // `node.next.as_ref().unwrap()` leaves the value where it is.
        let is_opened = *self.peek() == T::Dot
            && matches!(self.peek2(), T::Ident(w) if w == "unwrap" || w == "expect");
        let looks_inside = matches!(name, "as_ref" | "as_deref") && is_opened && is_place;
        let is_of_entry = name == "iter_mut" && self.entry_until == kids[0].span.end;
        let name = match name == "or_insert_with" && kids.get(1).is_some_and(gives_empty) {
            true => {
                kids.truncate(1);
                "or_default"
            }
            false => name,
        };
        // `node.next.as_ref().map(f)` does so as well.
        let stays_there = matches!(name, "as_ref" | "as_deref")
            && self.beside.ends
            && is_place
            && *self.peek() == T::Dot
            && matches!(self.peek2(), T::Ident(w) if habits::takes_out(w));
        let may_be_list = |n: &Node| {
            habits::is_place(n) || matches!(n.kind, Kind::Call | Kind::ArrayLit | Kind::ArrayRepeat)
        };
        let is_list = kids.len() == 1 && may_be_list(&kids[0]);
        // What such a lambda takes along goes away with its thread, which can show.
        let takes_along = |n: &Node| {
            let is_thread = matches!(&*n.val, "thread::spawn" | "std::thread::spawn");
            is_thread && n.kids.first().is_some_and(|f| f.val == "move")
        };
        let is_thread = self.beside.ends && kids.len() == 1 && takes_along(&kids[0]);
        let places_in = elements::list_of(&kids).filter(|_| self.beside.maps);
        if let Some(list) = &places_in {
            elements::by_position_alone(name, &mut kids, list);
        }
        let is_own = |f: &str| self.beside.gives.iter().any(|own| own == f);
        let (name, kids) = match name {
            "flat_map" => super::flat::of_options(kids, &is_own),
            _ => (name, kids),
        };
        // `map.get(k).into_iter().flatten()`: what is there or not gives one value or none.
        let kids = match name {
            "flatten" | "flat_map" | "chain" | "count" | "enumerate" | "zip" if begins_here => {
                super::flat::one_or_none(kids, &is_own)
            }
            _ => kids,
        };
        let mut n = match name {
            _ if made_as.is_some() => Node::new(Kind::Call, made_as.unwrap_or_default(), kids),
            _ if calls_own => Node::new(Kind::Call, ".iter", kids),
            _ if says_own => Node::new(Kind::Call, format!(".{name}"), kids),
            "fmt" if self.shows_debug && kids.len() == 2 => habits::debug_of(kids),
            "fmt" if self.shows_as.is_some() && kids.len() == 2 => {
                habits::handed_on(self.shows_as.map_or("", |(_, hand)| hand), kids)
            }
            // That of a `Formatter`, unless the program has one.
            "pad" if is_own(name) => Node::new(Kind::Call, ".pad", kids),
            // `shared.as_ref().clone()` is a copy of the value and no other owner of it.
            "as_ref"
                if self.keeps_stars
                    && kids.len() == 1
                    && is_place
                    && *self.peek() == T::Dot
                    && matches!(self.peek2(), T::Ident(w) if w == "clone") =>
            {
                Node::new(Kind::Unary, "*", kids)
            }
            // Every value is a copy there, and of `vec![x; n]` the last one is `x` itself.
            "take" if self.beside.copies && kids[0].val == "std::iter::repeat" => {
                Node::new(Kind::Call, ".take", kids)
            }
            _ if looks_inside && kids.len() == 1 => Node::new(Kind::Call, ".seen", kids),
            _ if stays_there && kids.len() == 1 => Node::new(Kind::Call, crate::ast::AS_REF, kids),
            // The list stays until the statement is over, which can show.
            "iter" if self.beside.ends && is_list && !is_place && *self.peek() == T::Dot => {
                Node::new(Kind::Ref, "&", kids)
            }
            // The list goes away with what is done to it, which can show.
            "into_iter" if self.beside.ends && is_list && *self.peek() == T::Dot => {
                Node::new(Kind::Call, crate::ast::ONE_BY_ONE, kids)
            }
            "join" if is_thread => habits::call(".join", kids),
            // That of an `OsString` can fail in Rust, as what follows says.
            "into_string" if kids.len() == 1 && self.is_checked_next() => {
                habits::call("ok::<string, string>", kids)
            }
            "as_str" if kids.len() == 1 && self.gives_option() => habits::call(".as_text", kids),
            // `chars.as_str()`: the text that is still to come. It is made here, so there is
            // nothing to be lent.
            "as_str" if kids[0].kind == Kind::Var && self.is_asked(&kids[0].val) => {
                self.lent_until = 0;
                let rest = habits::call(".to_vec", kids);
                habits::call(".join", vec![rest, Node::new(Kind::Str, "", vec![])])
            }
            // `first().cloned()` is an owner more, and what `first()` gives alone is none.
            "cloned" | "copied" if self.counts_owners && habits::gives_one(&kids[0]) => {
                Node::new(Kind::Call, "clone", kids)
            }
            "flush" if self.streams.has_own && kids.len() == 1 => habits::call(".flush_all", kids),
            _ if self.sockets || self.streams.has_own || !self.readers.is_empty() => {
                let is_lent = kids.first().is_some_and(|k| k.kind == Kind::Ref);
                // A text can be lent as well, where no socket is near.
                match name == "lines" && is_lent && !self.sockets {
                    true => Err(kids),
                    false => sockets::method(name, kids, &self.readers),
                }
                .unwrap_or_else(|kids| habits::method(name, kids, &wanted))
            }
            _ => habits::method(name, kids, &wanted),
        };
        // How many there are is the same whether they change or not.
        if let Some(list) = places_in.filter(|_| name != "count") {
            elements::of_list(&mut n, &list);
        }
        if is_of_entry {
            self.entry_before(&n, start)?;
        }
        let is_entry = matches!(name, "or_default" | "or_insert" | "or_insert_with");
        if is_entry && n.kind == Kind::Ref && n.kids[0].kind == Kind::Index {
            n = self.entry(n, name == "or_default", end)?;
        }
        if name == "unwrap_or_default" {
            n = self.start_written(n);
        }
        if name == "as_str" && !says_own {
            self.said_str = Some(self.pos);
        }
        // What gives its values one by one is made a list by `collect` only.
        let mut n = match two_kinds {
            Some(kinds) => habits::into_two(n, kinds),
            None => n,
        };
        // `s.iter().take(n)` of a set is not its own `take`.
        let is_said = begins_here && name == "take" && n.val == ".take" && n.kids.len() == 2;
        if is_said && !matches!(n.kids[1].kind, Kind::Int | Kind::Ref | Kind::Str) {
            n.val = crate::ast::TAKE_SOME.to_string();
        }
        // Nothing else says what type an `error` is asked for.
        let asks_for_one = matches!(name, "is" | "downcast" | "downcast_ref");
        if !types.is_empty() && (asks_for_one || self.beside.typed.iter().any(|f| f == name)) {
            if let Some(".") = n.val.strip_suffix(name) {
                let all: Vec<String> = types.iter().map(|t| t.name()).collect();
                n.val = format!(".{name}::<{}>", all.join(", "));
            }
        }
        // `.collect::<Result<String, _>>()` makes the text of all of them once none went wrong.
        let is_whole = |n: &Node| matches!(&*n.val, ".all_ok" | ".all_some");
        let is_made = n.val == ".map" && n.kids.first().is_some_and(is_whole);
        if name == "collect" && (is_whole(&n) || is_made) {
            return Ok(n.at(self.span(start, end)));
        }
        let is_list = name == "collect" && !n.val.starts_with(".to_") && n.val != ".join";
        // Where something goes through the list, all functions before it are called first.
        let goes_through = match self.peek() {
            T::LBrace => true,
            T::Dot => matches!(self.peek2(), T::Ident(w)
                if matches!(w.as_str(), "iter" | "into_iter" | "first" | "get" | "len" | "is_sorted" | "cmp" | "partial_cmp")),
            _ => false,
        };
        // `list.pop().into_iter().collect()`: what a function gives may be an `option`.
        // What was made for `collect` itself has no place in the text yet.
        let is_same = n.span.end != 0;
        let is_open = begins_here && is_same && n.kind == Kind::Call && n.val.starts_with('.');
        // `(0..n).map(f)` does nothing yet when `f` shows, unless something says that it is done.
        let is_late = is_list && super::late::is_of_range(&n) && self.shows(&n);
        let is_done = is_open || is_late || goes_through && habits::has_function(&n);
        // A function of a type of the program can give a range or a set. One that is called
        // `collect` itself, with arguments, is no `collect` of Rust.
        let is_lazy = is_list && (habits::is_lazy(&n, self.beside.next) || self.is_of_lazy(&n));
        let is_own = is_list
            && n.kind == Kind::Call
            && n.val != ".collect"
            && n.val
                .strip_prefix('.')
                .is_some_and(|f| self.is_own_function(f));
        if is_list && !is_done && !is_own && habits::has_function(&n) {
            self.collected = n.span.end;
        }
        let n = match is_own || is_list && is_done || is_lazy {
            true => Node::new(Kind::Call, ".to_vec", vec![n]),
            false => n,
        };
        // One that says nothing leaves the value as it was.
        Ok(match n.span.end {
            0 => n.at(self.span(start, end)),
            _ => n,
        })
    }

    /// Whether what comes next asks a `Result` how it went.
    fn is_checked_next(&self) -> bool {
        const ASKS: [&str; 8] = [
            "unwrap",
            "expect",
            "ok",
            "map",
            "map_err",
            "unwrap_or",
            "unwrap_or_else",
            "unwrap_or_default",
        ];
        *self.peek() == T::Question
            || *self.peek() == T::Dot
                && matches!(self.peek2(), T::Ident(w) if ASKS.contains(&w.as_str()))
    }

    fn is_own_function(&self, name: &str) -> bool {
        self.functions.iter().any(|f| f == name)
    }

    /// `(a, b)`; returns where it ends.
    fn arguments(&mut self, args: &mut Vec<Node>) -> R<u32> {
        let before = self.pos.checked_sub(1).map(|at| &self.toks[at].t);
        let of_variant = matches!(before, Some(T::Ident(w))
            if matches!(crate::defs::last_part(w), "ok" | "err" | "some")
                || crate::defs::last_part(w).starts_with(char::is_uppercase));
        self.expect(T::LParen)?;
        self.in_header(false, |p| {
            p.list(&T::RParen, |p| {
                // `ok(())` hands over nothing.
                if of_variant && *p.peek() == T::LParen && *p.peek2() == T::RParen {
                    p.bump()?;
                    p.bump()?;
                } else {
                    args.push(habits::as_function(p.ranged()?));
                }
                Ok(())
            })
        })
    }

    pub(super) fn primary(&mut self) -> R<Node> {
        let start = self.cur().start;
        let negated = std::mem::take(&mut self.negated);
        // One more than the greatest `i64`, which only its negative is: a `u64` like all above it.
        if !negated && matches!(self.peek(), T::Int(d) if d == PAST_I64) {
            let digits = PAST_I64_HEX.to_string();
            self.toks[self.pos].t = T::Typed(Box::new((digits, "u64")));
        }
        match self.peek() {
            T::If => return self.if_stmt(),
            T::Match => return self.match_expr(),
            // Every block is checked in the same way.
            T::Ident(w) if w == "unsafe" && *self.peek2() == T::LBrace => {
                self.bump()?;
                return self.in_header(false, Self::primary);
            }
            T::Label(_) if *self.peek2() == T::Colon => return self.labeled(),
            T::Ident(w) if w == "loop" && *self.peek2() == T::LBrace => {
                return self.loop_(String::new())
            }
            T::LBracket => return self.array_literal(),
            // What a lambda uses from around it is only lent in most cases, but one that changes
            // a number changes a copy of its own.
            T::Ident(w) if w == "move" && matches!(self.peek2(), T::Pipe | T::OrOr) => {
                self.bump()?;
                self.for_thread = false;
                let mut lambda = self.lambda()?;
                lambda.val = "move".to_string();
                return Ok(lambda);
            }
            T::Ident(_) => return self.name(),
            T::Lt => {
                self.name_of_type(false)?;
                return self.name();
            }
            T::LParen if *self.peek2() == T::RParen => {
                self.bump()?;
                self.bump()?;
                let span = self.span(start, self.last_end);
                return Ok(Node::new(Kind::Var, crate::ast::NOTHING, vec![]).at(span));
            }
            T::LParen => {
                self.bump()?;
                let inner = self.in_header(false, Self::ranged)?;
                if self.eat(&T::Comma)? {
                    return self.tuple(inner, start);
                }
                self.expect(T::RParen)?;
                return Ok(inner);
            }
            T::Int(_) | T::Typed(..) | T::Float(_) | T::Char(_) | T::Str(_) | T::Plain(_) | T::Bytes(_) | T::Raw(_) | T::True | T::False => {
            }
            T::Pipe | T::OrOr => return self.lambda(),
            // What is worked out while compiling is the same at any time.
            T::Const if *self.peek2() == T::LBrace => {
                self.bump()?;
                let mut body = self.block()?;
                return Ok(match body.kids.len() {
                    1 if crate::ast::is_value(&body.kids[0]) => body.kids.swap_remove(0),
                    _ => self.block_as_value(body),
                });
            }
            // `{ let a = f(); a + 1 }` gives its last value, as an arm does.
            T::LBrace if !self.header => {
                let body = self.block()?;
                return Ok(self.block_as_value(body));
            }
            T::LBrace => {
                return self.err(
                    "E0002",
                    "a block stands only after `if`, `else`, `while`, `for`, `loop` or `=>`; write what is in it without the braces".to_string(),
                )
            }
            other => {
                let found = other.describe();
                let msg = match self.slip() {
                    Some(hint) => format!("found {found}; {hint}"),
                    None => format!("expected an expression, found {found}"),
                };
                return self.err("E0002", msg);
            }
        }
        let (t, _, end) = self.bump()?;
        let (kind, val) = match t {
            T::Raw(bytes) => {
                let span = self.span(start, end);
                let number = |b: u8| {
                    let digits = Node::new(Kind::Int, b.to_string(), vec![]).at(span);
                    Node::new(Kind::Call, "to_u8", vec![digits]).at(span)
                };
                let numbers = bytes.into_iter().map(number).collect();
                return Ok(Node::new(Kind::ArrayLit, "", numbers).at(span));
            }
            T::Bytes(text) => {
                let span = self.span(start, end);
                let text = Node::new(Kind::Str, text, vec![]).at(span);
                return Ok(Node::new(Kind::Call, ".bytes", vec![text]).at(span));
            }
            T::Typed(number) => {
                let (digits, of_type) = *number;
                // Only its negative has room for the last one, see `negative_of_kind`.
                let is_one_more = match (of_type, crate::ast::int_value(&digits)) {
                    ("i8", Some(n)) => n == 1 << 7,
                    ("i16", Some(n)) => n == 1 << 15,
                    ("i32", Some(n)) => n == 1 << 31,
                    _ => false,
                };
                if is_one_more {
                    let msg = format!("`{digits}{of_type}` is out of range for its type");
                    return self.err("E0003", msg);
                }
                let function = habits::converts_to(of_type).unwrap_or("to_i64");
                let kind = match of_type {
                    "f32" => Kind::Float,
                    // It says its number by its digits.
                    "big" => Kind::Str,
                    _ => Kind::Int,
                };
                let span = self.span(start, end);
                // By its digits alone it would be read as another one of a kind.
                let digits = match kind == Kind::Int && digits == PAST_I64 {
                    true => PAST_I64_HEX.to_string(),
                    false => digits,
                };
                let number = Node::new(kind, digits, vec![]).at(span);
                return Ok(Node::new(Kind::Call, function, vec![number]).at(span));
            }
            T::Int(d) => (Kind::Int, d),
            T::Float(d) => (Kind::Float, d),
            T::Char(c) => (Kind::Char, c),
            T::Str(text) => {
                let text = Node::new(Kind::Str, text, vec![]).at(self.span(start, end));
                return Ok(template::filled(&text).unwrap_or(text));
            }
            T::Plain(text) => (Kind::Str, text),
            t => (Kind::Bool, (t == T::True).to_string()),
        };
        Ok(Node::new(kind, val, vec![]).at(self.span(start, end)))
    }

    /// `(a, b)`, with the first value and the comma already read.
    fn tuple(&mut self, first: Node, start: u32) -> R<Node> {
        let mut values = vec![first];
        let end = self.in_header(false, |p| {
            p.list(&T::RParen, |p| {
                values.push(p.ranged()?);
                Ok(())
            })
        })?;
        match tuple(values) {
            Ok(n) => Ok(n.at(self.span(start, end))),
            Err(count) => self.err("E0002", super::tuple_size(count)),
        }
    }

    /// `|a, b| value` or `|a| { .. }`
    fn lambda(&mut self) -> R<Node> {
        self.nested(Self::lambda_inner)
    }

    fn lambda_inner(&mut self) -> R<Node> {
        let start = self.cur().start;
        let mut kids = Vec::new();
        let mut apart = Vec::new();
        if !self.eat(&T::OrOr)? {
            self.expect(T::Pipe)?;
            self.list(&T::Pipe, |p| {
                kids.push(p.lambda_param(&mut apart)?);
                Ok(())
            })?;
        }
        let gives = match self.eat(&T::Arrow)? {
            true => said::of_lambda(self.ty()?.ty.get()),
            false => String::new(),
        };
        let known = self.known.len();
        kids.iter().for_each(|p| self.hides(&p.val));
        for (pattern, _) in &apart {
            self.hides_bound(std::slice::from_ref(pattern));
        }
        let returned = self.returned.take();
        self.lambdas += 1;
        let wants_option = std::mem::take(&mut self.gives_to_option);
        let is_nothing = *self.peek() == T::LParen && *self.peek2() == T::RParen;
        let mut body = if *self.peek() == T::LBrace {
            let own = self.own_variables(&mut kids);
            let mut body = self.block()?;
            body.kids.splice(0..0, own);
            body
        } else if is_nothing {
            // `|_| ()` does nothing and gives nothing.
            let from = self.cur().start;
            self.bump()?;
            self.bump()?;
            Node::new(Kind::Block, "", vec![]).at(self.span(from, self.last_end))
        } else {
            // `|x| sum += x` is the block with that statement.
            let mut value = match self.peek() {
                T::For => self.for_stmt()?,
                T::While => self.while_stmt()?,
                _ => self.simple_stmt()?,
            };
            if wants_option && *self.peek() == T::RParen && self.said_str == Some(self.pos) {
                value = self.as_option(value);
            }
            let span = value.span;
            Node::new(Kind::Block, "", vec![value]).at(span)
        };
        self.returned = returned;
        self.known.truncate(known);
        self.lambdas -= 1;
        // A chain that is given away as it is would not have been gone through in Rust.
        if let Some(value) = habits::last_value(&mut body).filter(|v| v.span.end == self.collected)
        {
            let list = std::mem::replace(value, Node::new(Kind::Block, "", vec![]));
            let span = list.span;
            *value = Node::new(Kind::Call, ".to_vec", vec![list]).at(span);
        }
        match self.beside.ends && kids.len() > 1 {
            true => self.taken_apart_in_order(&mut body, apart, &mut kids),
            false => self.taken_apart_in(&mut body, apart),
        }
        body.val = gives;
        let end = body.span.end;
        kids.push(body);
        Ok(Node::new(Kind::Lambda, "", kids).at(self.span(start, end)))
    }

    /// `a`, `(a, b)` or either with `: type`. A `&` before it says nothing here: a borrowed
    /// variable stands for the value. What the body takes `apart` first is `|Reverse(x)|`,
    /// `|&Point { x, .. }|` or `|(first, ..)|`.
    fn lambda_param(&mut self, apart: &mut Vec<super::opened::Apart>) -> R<Node> {
        let start = self.cur().start;
        self.skip_borrow()?;
        if self.is_pattern_ahead() {
            let whole = self.whole_of_pattern(apart)?;
            self.lends = None;
            let mut kids = Vec::new();
            if self.eat(&T::Colon)? {
                kids.push(self.ty()?);
            }
            return Ok(Node::new(Kind::Bind, whole, kids).at(self.span(start, self.last_end)));
        }
        let mutable = self.eat(&T::Mut)?;
        let mut names = self.names(true)?;
        if mutable && names::parts(&names).is_none() {
            names = format!("mut {names}");
        }
        let mut kids = Vec::new();
        if self.eat(&T::Colon)? {
            kids.push(self.ty()?);
        }
        Ok(Node::new(Kind::Bind, names, kids).at(self.span(start, self.last_end)))
    }

    /// What starts with a name: a variable, a call or a struct literal.
    fn name(&mut self) -> R<Node> {
        let (mut name, s, mut e) = self.path("a name")?;
        let owner = self.of_type.as_ref().and_then(|(of, _)| match of {
            Ty::Named(own, _) if library_name(*of).is_none() => Some(owner_name(own)),
            of => library_name(*of),
        });
        let of_self = name.starts_with("Self::");
        // `Self::Weight::default()`
        let of_given = name.rsplit_once("::").and_then(|(of, last)| {
            let of = of.starts_with("Self::").then(|| self.aliased(of, &[]))??;
            Some((of, last.to_string()))
        });
        if let Some((of, last)) = of_given {
            name = match (library_name(of), of) {
                (Some(_), _) if last == "default" && *self.peek() == T::LParen => {
                    self.arguments(&mut Vec::new())?;
                    let span = self.span(s, self.last_end);
                    let name = format!("empty::<{}>", of.name());
                    return Ok(Node::new(Kind::Call, name, vec![]).at(span));
                }
                (Some(own), _) => format!("{own}::{last}"),
                (_, Ty::Named(own, _)) => format!("{}::{last}", owner_name(own)),
                _ => name,
            };
        }
        if let Some(own) = owner {
            if let Some(rest) = name
                .strip_prefix("Self")
                .filter(|r| r.is_empty() || r.starts_with("::"))
            {
                name = format!("{own}{rest}");
            }
        }
        if name.contains(['.', ':']) {
            self.asks_for_text(&name)?;
        }
        let mut types = self.turbofish()?;
        // `Grid::new()` where `type Grid = Vec<Vec<char>>;`
        if let (true, Some((alias, last))) = (types.is_empty(), name.split_once("::")) {
            if let Some(ty) = self.aliased(alias, &[]) {
                if matches!(ty, Ty::Vec(_) | Ty::String) && matches!(last, "new" | "with_capacity")
                    || library_name(ty).is_some() && matches!(last, "new" | "default")
                {
                    let _capacity = self.arguments(&mut Vec::new())?;
                    let name = format!("empty::<{}>", ty.name());
                    let span = self.span(s, self.last_end);
                    return Ok(Node::new(Kind::Call, name, vec![]).at(span));
                }
                if let Ty::Named(own, args) = ty {
                    name = format!("{}::{last}", owner_name(own));
                    types = args.to_vec();
                } else if ty.is_scalar() {
                    name = format!("{}::{last}", ty.name());
                } else if ty == Ty::String {
                    name = format!("String::{last}");
                }
            }
        }
        // `Vec::<i64>::new()`
        if !types.is_empty() && *self.peek() == T::Colon && *self.peek2() == T::Colon {
            self.bump()?;
            self.bump()?;
            let (last, _, end) = self.path("a function")?;
            // Its type is written nowhere else, so it goes with the call.
            let is_empty = matches!(last.as_str(), "new" | "default" | "with_capacity");
            // `Box::<u8>::new(x)` is given what it holds.
            let is_empty = is_empty && (last != "new" || *self.peek2() == T::RParen);
            if let Some(ty) = habits::type_of(&name, &types).filter(|_| is_empty) {
                let _capacity = self.arguments(&mut Vec::new())?;
                let name = format!("empty::<{}>", ty.name());
                let span = self.span(s, self.last_end);
                return Ok(Node::new(Kind::Call, name, vec![]).at(span));
            }
            (name, e) = (format!("{name}::{last}"), end);
        }
        if name == "loop" {
            return Err(SyntaxError {
                code: "E0002",
                msg: "`loop` stands before a block: `loop { .. }`".to_string(),
                start: s,
                end: e,
            });
        }
        if name == "not" && matches!(self.peek(), T::Ident(_) | T::True | T::False | T::Bang) {
            return Err(SyntaxError {
                code: "E0002",
                msg: "`not a` is `!a`".to_string(),
                start: s,
                end: e,
            });
        }
        if let Some(whole) = self.opened.get(&name) {
            name = whole.clone();
        }
        if *self.peek() != T::LParen {
            if let Some(constant) = self.constant_of_type(&name, &types, of_self) {
                return Ok(Node::new(Kind::Var, constant, vec![]).at(self.span(s, e)));
            }
            let of_handle = self.shared_path(&name);
            let of_program = self
                .made_by_program(&name)
                .map(|own| habits::function_of(&["x"], |args| Node::new(Kind::Call, own, args)));
            if let Some(function) = of_program
                .or(of_handle)
                .or_else(|| habits::function_path(&name, &types, self.asks_for_kinds))
                .or_else(|| self.named_by_trait(&name, &types))
            {
                return Ok(function.at(self.span(s, e)));
            }
        }
        let var = |p: &Self, name: &str| Node::new(Kind::Var, name, vec![]).at(p.span(s, e));
        match self.peek() {
            T::LParen => {
                if let Some((receiver, function)) = name.rsplit_once('.') {
                    // `Fixed::<8>::ONE.to_f64()`
                    if let Some(of) = self.constant_of_type(receiver, &types, of_self) {
                        return self.method(var(self, &of), function, &[], e);
                    }
                    let receiver = var(self, receiver);
                    return self.method(receiver, function, &types, e);
                }
                let mut args = Vec::new();
                let end = self.arguments(&mut args)?;
                for a in &args {
                    self.not_too_early(a)?;
                }
                self.bounds_for(crate::defs::last_part(&name), &mut args);
                let is_text = matches!(args.as_slice(), [text] if text.kind == Kind::Str);
                if let Some(own) = self.made_by_program(&name).filter(|_| !is_text) {
                    let span = self.span(s, end);
                    return Ok(Node::new(Kind::Call, own, args).at(span));
                }
                // `lines()` are those of the input.
                let of_input =
                    OF_INPUT.contains(&name.as_str()) && !self.beside.of_input.contains(&name);
                if args.is_empty() && of_input {
                    let span = self.span(s, end);
                    let input = Node::new(Kind::Call, "read_input", vec![]).at(span);
                    let call = Node::new(Kind::Call, format!(".{name}"), vec![input]);
                    return Ok(call.at(span));
                }
                if args.is_empty()
                    && (name == "Default::default" || name.ends_with("default::Default::default"))
                {
                    let at = self.span(s, end);
                    let value = match &self.default_for {
                        Some(of) => of.value(self.lambdas),
                        None => habits::function("Default::default", vec![]).ok(),
                    };
                    return match value {
                        Some(n) => Ok(n.at(at)),
                        None => self.err("E0005", NO_LENGTH.to_string()),
                    };
                }
                if let Some(reader) = said::reader(&name).filter(|_| args.len() == 1) {
                    let span = self.span(s, end);
                    return Ok(match (&*name, types.as_slice()) {
                        (name, [ty]) if name.ends_with("TryInto::try_into") => {
                            habits::call(&format!("{}::try_from", ty.name()), args)
                        }
                        _ => habits::method(reader, args, &types),
                    }
                    .at(span));
                }
                let is_read = !types.is_empty() && args.iter().any(said::reads);
                let args = match self.stream_function(&name, args) {
                    Ok(known) => return Ok(known.at(self.span(s, end))),
                    Err(args) => args,
                };
                self.not_a_target(&name, &args)?;
                if self.is_swap(&name) {
                    if let Some(swapped) = self.targets_swapped(&args, self.span(s, end))? {
                        self.tails = true;
                        return Ok(swapped);
                    }
                }
                let size = habits::size_of(&name, &types).filter(|_| args.is_empty());
                let known = self.shared_function(&name, args);
                let known = size.map_or(known, Ok);
                if let (Ok(channel), [ty]) = (&known, types.as_slice()) {
                    if matches!(channel.val.as_str(), "mpsc::channel" | "mpsc::sync_channel") {
                        let ends = ["sender", "receiver"].map(|end| Ty::with_args(end, &[*ty]));
                        self.ends = Ty::tuple(&ends);
                    }
                }
                if let Some(reader) = habits::json_reader(&name) {
                    name = reader.to_string();
                }
                let of_rust =
                    |args| habits::function(&name, args).map(|n| self.of_library(&name, n));
                let of_trait = |args| self.called_by_trait(&name, args, &types);
                let known = known.or_else(of_rust).or_else(of_trait);
                let mut n = match known.map(|n| self.start_written(n)) {
                    // `Ok::<i64, String>(n)`: nothing else may say what the other type is.
                    Ok(mut made)
                        if !types.is_empty() && crate::ast::is_known_variant(&made.val) =>
                    {
                        made.val = typed(&made.val, &types);
                        made
                    }
                    Ok(known) if is_read => said::typed(known, &types).ok_or(SyntaxError {
                        code: "E0002",
                        msg: format!(
                            "say of which type this is where it is read, as in `text.parse::<{}>()`",
                            types[0].name()
                        ),
                        start: s,
                        end: e,
                    })?,
                    Ok(known) => known,
                    // `make::<Dog>()` says what nothing else may say.
                    Err(args) if !types.is_empty() && *self.peek() != T::Colon => {
                        Node::new(Kind::Call, typed(&name, &types), args)
                    }
                    Err(args) => Node::new(Kind::Call, name, args),
                };
                // `{:?}` shows an option as one.
                let shows_all = |t: &Node| t.kind == Kind::Str && t.val.contains("?}");
                if n.val == "print" && !n.kids.first().is_some_and(shows_all) {
                    let shown = std::mem::take(&mut n.kids).into_iter();
                    n.kids = shown.map(habits::as_element).collect();
                }
                template::take_names_out(&n.val, &mut n.kids);
                Ok(n.at(self.span(s, end)))
            }
            T::Bang if *self.peek2() == T::LBracket && name == "vec" => {
                self.bump()?;
                self.array_literal()
            }
            T::Bang if *self.peek2() == T::LParen && name == "matches" => {
                self.bump()?;
                self.matches(s)
            }
            T::Bang if *self.peek2() == T::LParen && macro_name(&name).is_some() => {
                self.bump()?;
                let (mut made, end) = self.called_macro(&name)?;
                // A text that `{:?}` writes as it is.
                if name == "format_args" {
                    let span = self.span(s, end);
                    made = Node::new(Kind::Call, "std::format_args", vec![made.at(span)]);
                }
                // What `Display` writes to is a text, also in a file with sockets.
                if (self.sockets || self.streams.has_own) && !self.shows {
                    sockets::written(&mut made);
                }
                Ok(made.at(self.span(s, end)))
            }
            T::Bang if matches!(self.peek2(), T::LParen | T::LBracket) && !name.contains('.') => {
                let instead = match name.as_str() {
                    "println" | "print" => "write `print(..)`, which ends the line",
                    "vec" => "a list is `[a, b, c]` or `[value; count]`",
                    "unreachable" | "todo" | "unimplemented" => "write `panic(\"..\")`",
                    _ => "write the function call without the `!`",
                };
                self.err("E0002", format!("`{name}!` is not known; {instead}"))
            }
            // In a header `name {` starts the block, unless a field follows.
            T::LBrace if !self.header || self.field_follows() => {
                if name.contains('.') {
                    return Err(SyntaxError {
                        code: "E0009",
                        msg: format!("`{name}` is a field path: it cannot be built"),
                        start: s,
                        end: e,
                    });
                }
                let made = self.struct_literal(name, s)?;
                if !types.is_empty() && said::reads(&made) {
                    return Err(SyntaxError {
                        code: "E0002",
                        msg: format!(
                            "the types of `{0}` are said where the value gets a name: `let x: {0}<..> = {0} {{ .. }};`",
                            made.val
                        ),
                        start: s,
                        end: e,
                    });
                }
                Ok(made)
            }
            _ => Ok(match habits::variable(&name) {
                // `None::<i64>`
                Some(known) if known.val == "none" && !types.is_empty() => {
                    Node::new(Kind::Call, typed("none", &types), vec![]).at(self.span(s, e))
                }
                Some(known) => known.at(self.span(s, e)),
                None => var(
                    self,
                    name.rsplit_once("mpsc::").map_or(&name, |(_, last)| last),
                ),
            }),
        }
    }

    /// What a path through a module of Rust's library stands for is never a function of the
    /// program: for `std::cmp::max(a, b)` in a file with a function `max` the library is named.
    /// A path through a type, as `f64::max`, is left to the checker, which knows the type.
    fn of_library(&self, written: &str, mut call: Node) -> Node {
        let module = written.rsplit("::").nth(1).unwrap_or_default();
        let through_module = module.starts_with(|c: char| c.is_ascii_lowercase())
            && !crate::types::BUILTIN_TYPES.contains(&module);
        let is_plain = call.kind == Kind::Call && !call.val.contains([':', '.']);
        // In a module the one of another file can be seen as well.
        let is_often = self.in_module && super::nested::OFTEN_OWN.contains(&&*call.val);
        if through_module && is_plain && (is_often || self.functions.contains(&call.val)) {
            call.val = format!("std::{}", call.val);
        }
        call
    }

    /// `matches!(value, pattern | pattern)`, with the name already read.
    fn matches(&mut self, start: u32) -> R<Node> {
        self.expect(T::LParen)?;
        self.in_header(false, |p| {
            let value = p.expr(0)?;
            p.expect(T::Comma)?;
            let at = p.cur().start;
            let mut arm = p.patterns()?;
            arm.extend(p.guard()?);
            let span = p.span(at, p.last_end);
            p.eat(&T::Comma)?;
            let (_, end) = p.expect(T::RParen)?;
            let mut whole = fits(value, arm, span).at(p.span(start, end));
            // `matches!(x, A(n) | B(n) if n > 1)`
            let arm = whole.kids.remove(1);
            whole.kids.splice(1..1, super::stmts::one_each(arm));
            Ok(whole)
        })
    }

    /// Whether `{ name:` or `{ name,` comes next, which no block starts with.
    fn field_follows(&self) -> bool {
        let at = |i: usize| self.toks.get(self.pos + i).map(|t| &t.t);
        matches!(at(1), Some(T::Ident(_))) && matches!(at(2), Some(T::Colon | T::Comma))
    }

    /// `Name { field: value, .. }`, with the name already read. A field written
    /// without a value takes the variable of the same name.
    fn struct_literal(&mut self, name: String, start: u32) -> R<Node> {
        self.expect(T::LBrace)?;
        let mut inits: Vec<Node> = Vec::new();
        let mut others = None;
        let end = self.in_header(false, |p| {
            p.list(&T::RBrace, |p| {
                if *p.peek() == T::DotDot && p.fields.contains_key(&name) {
                    p.bump()?;
                    let value = habits::looked_at(p.expr(0)?);
                    others = Some(match value.kind == Kind::Call && value.val == "empty" {
                        true => {
                            Node::new(Kind::Call, format!("{name}::default"), vec![]).at(value.span)
                        }
                        false => value,
                    });
                    return Ok(());
                }
                inits.push(p.field_init(Some(&name))?);
                Ok(())
            })
        })?;
        let span = self.span(start, end);
        let literal = |inits: Vec<Node>| Node::new(Kind::StructLit, name.clone(), inits).at(span);
        let Some(others) = others else {
            return Ok(literal(inits));
        };
        // `..other` gives every field that is not there.
        let fields = self.fields.get(&name).cloned().unwrap_or_default();
        let is_place = matches!(others.kind, Kind::Var | Kind::Field | Kind::Index);
        let from = match is_place {
            true => others.clone(),
            false => Node::new(Kind::Var, "others", vec![]).at(span),
        };
        for f in fields {
            if !inits.iter().any(|i| i.val == f) {
                let value = field(from.clone(), &f).at(span);
                inits.push(Node::new(Kind::FieldInit, f, vec![value]).at(span));
            }
        }
        if is_place {
            return Ok(literal(inits));
        }
        let body = Node::new(Kind::Block, "", vec![literal(inits)]).at(span);
        self.tails = true;
        let named = Node::new(Kind::Pattern, "others", vec![]).at(span);
        let arm = Node::new(Kind::Arm, "", vec![named, body]).at(span);
        Ok(Node::new(Kind::Match, "", vec![others, arm]).at(span))
    }

    /// Whether `[..]` comes next.
    fn is_all(&self) -> bool {
        self.toks
            .get(self.pos + 2)
            .is_some_and(|t| t.t == T::RBracket)
    }

    /// `field: value` of a value of the type `owner`, if it is known which one.
    pub(super) fn field_init(&mut self, owner: Option<&str>) -> R<Node> {
        if *self.peek() == T::DotDot {
            return self.err(
                "E0002",
                "a struct literal gives every field; there is no `..`".to_string(),
            );
        }
        // The values of a tuple are numbered, which matters to patches only.
        let (field, start, end) = match self.peek() {
            T::Int(_) if *self.peek2() == T::Colon => match self.bump()? {
                (T::Int(number), start, end) => (number, start, end),
                _ => return self.err("E0002", "expected a field name".to_string()),
            },
            _ => self.ident("a field name")?,
        };
        let value = if self.eat(&T::Colon)? {
            // The `}` after it ends the literal, so a `.collect()` there makes what the field
            // holds and not what the function gives.
            let returned = self.returned.take();
            let value = self.ranged();
            self.returned = returned;
            value?
        } else {
            Node::new(Kind::Var, field.clone(), vec![]).at(self.span(start, end))
        };
        let is_empty = value.kind == Kind::Call && value.val == "empty";
        let span = value.span;
        let ty = owner.filter(|_| is_empty);
        let value = match ty.and_then(|owner| self.type_of_field(owner, &field)) {
            Some(Ty::Unit) => return self.err("E0005", NO_LENGTH.to_string()),
            Some(ty) => super::entries::start(ty).map_or(value, |start| start.at(span)),
            None if is_empty && self.array_fields.contains(&field) => {
                return self.err("E0005", NO_LENGTH.to_string());
            }
            None => value,
        };
        let end = value.span.end;
        Ok(Node::new(Kind::FieldInit, field, vec![value]).at(self.span(start, end)))
    }

    /// `[a, b, c]` or `[value; count]`.
    fn array_literal(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::LBracket)?;
        self.in_header(false, |p| {
            let mut elems = Vec::new();
            if *p.peek() != T::RBracket {
                elems.push(p.ranged()?);
            }
            if elems.len() == 1 && p.eat(&T::Semi)? {
                elems.push(p.expr(0)?);
                let (_, end) = p.expect(T::RBracket)?;
                return Ok(Node::new(Kind::ArrayRepeat, "", elems).at(p.span(start, end)));
            }
            if elems.is_empty() || p.eat(&T::Comma)? {
                p.list(&T::RBracket, |p| {
                    elems.push(p.ranged()?);
                    Ok(())
                })?;
            } else {
                p.expect(T::RBracket)?;
            }
            let end = p.last_end;
            Ok(Node::new(Kind::ArrayLit, "", elems).at(p.span(start, end)))
        })
    }
}

/// `base.path`, joined to the name or the field path that `base` ends in.
pub(super) fn field(base: Node, path: &str) -> Node {
    let base = changes::place_of(base);
    match base.kind {
        Kind::Var => Node::new(Kind::Var, format!("{}.{path}", base.val), vec![]),
        Kind::Field => Node::new(Kind::Field, format!("{}.{path}", base.val), base.kids),
        _ => Node::new(Kind::Field, path, vec![base]),
    }
}

/// A name with the types that are written after it: `make::<Dog>`.
pub(super) fn typed(name: &str, types: &[Ty]) -> String {
    let all: Vec<String> = types.iter().map(|t| t.name()).collect();
    format!("{name}::<{}>", all.join(", "))
}
