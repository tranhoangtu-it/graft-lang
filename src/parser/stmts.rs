//! Statements, blocks and patterns.

use crate::ast::{Kind, Node, Span};
use crate::lexer::T;

use super::exprs::tuple;
use super::{habits, Parser, R};
use crate::names;
use crate::types::{is_tuple, tuple_name, Ty};

/// The operator of `a += b`, for the tokens that have one.
fn compound(t: &T) -> Option<&'static str> {
    Some(match t {
        T::PlusEq => "+",
        T::MinusEq => "-",
        T::StarEq => "*",
        T::SlashEq => "/",
        T::PercentEq => "%",
        T::AmpEq => "&",
        T::PipeEq => "|",
        T::CaretEq => "^",
        T::ShlEq => "<<",
        T::ShrEq => ">>",
        _ => return None,
    })
}

impl Parser {
    pub(super) fn block(&mut self) -> R<Node> {
        self.nested(|p| p.in_header(false, Self::block_inner))
    }

    fn block_inner(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::LBrace)?;
        let mut stmts = Vec::new();
        while *self.peek() != T::RBrace {
            if *self.peek() == T::Eof {
                return self.err(
                    "E0002",
                    "expected `}` to close the block, found end of input".to_string(),
                );
            }
            if self.starts_item() {
                self.inner_items()?;
                continue;
            }
            stmts.push(self.stmt()?);
            stmts.append(&mut self.after);
        }
        let end_comments = self.take_comments();
        let (_, e) = self.expect(T::RBrace)?;
        Ok(Node::new(Kind::Block, "", stmts)
            .at(self.span(start, e))
            .with_end_comments(end_comments))
    }

    /// One statement. The expression a block ends in without `;` is returned as it
    /// is, see `settle`.
    pub(super) fn stmt(&mut self) -> R<Node> {
        self.commented(Self::bare_stmt)
    }

    fn bare_stmt(&mut self) -> R<Node> {
        let start = self.cur().start;
        let node = match self.peek() {
            T::Let => self.let_stmt(start)?,
            T::If => self.if_stmt()?,
            T::Match => self.match_expr()?,
            T::While => self.while_stmt()?,
            T::For => self.for_stmt()?,
            T::Label(_) if *self.peek2() == T::Colon => self.labeled()?,
            T::Ident(w) if w == "loop" && *self.peek2() == T::LBrace => self.loop_(String::new())?,
            _ => {
                let s = self.simple_stmt()?;
                let ends_block = matches!(self.peek(), T::RBrace | T::Eof);
                // An `if` or a `match` gets here in parentheses.
                let is_whole = matches!(s.kind, Kind::If | Kind::Match);
                if (crate::ast::is_value(&s) || is_whole) && ends_block {
                    self.tails = true;
                    return Ok(s);
                }
                if ends_block {
                    return Ok(s);
                }
                let (_, end) = self.expect(T::Semi)?;
                let s = if crate::ast::is_value(&s) {
                    Node::new(Kind::ExprStmt, "", vec![s])
                } else {
                    s
                };
                return Ok(s.at(self.span(start, end)));
            }
        };
        // A loop with a value is one at the end of a block.
        if node.kind == Kind::Loop {
            if matches!(self.peek(), T::RBrace | T::Eof) {
                self.tails = true;
                return Ok(node);
            }
            self.expect(T::Semi)?;
            let span = node.span;
            return Ok(Node::new(Kind::ExprStmt, "", vec![node]).at(span));
        }
        // `if .. { } ;` and `match .. { } ;` are common enough; the `;` says nothing.
        if matches!(node.kind, Kind::If | Kind::Match) {
            self.eat(&T::Semi)?;
        }
        Ok(node)
    }

    /// `'name: ` and a loop.
    pub(super) fn labeled(&mut self) -> R<Node> {
        let (label, start, _) = self.bump()?;
        self.expect(T::Colon)?;
        let T::Label(label) = label else {
            return self.err("E0002", "expected a label".to_string());
        };
        let node = match self.peek() {
            T::While => self.while_stmt()?,
            T::For => self.for_stmt()?,
            T::Ident(w) if w == "loop" && *self.peek2() == T::LBrace => {
                self.loop_(label.clone())?
            }
            _ => {
                let msg = "a label stands before `loop`, `while` or `for`".to_string();
                return self.err("E0002", msg);
            }
        };
        let span = self.span(start, node.span.end);
        Ok(match node.kind {
            Kind::Loop => node.at(span),
            _ => Node::new(Kind::Labeled, label, vec![node]).at(span),
        })
    }

    /// `loop { .. }`, which has a value if a `break` gives one.
    pub(super) fn loop_(&mut self, label: String) -> R<Node> {
        let (_, start, e) = self.bump()?;
        let always = Node::new(Kind::Bool, "true", vec![]).at(self.span(start, e));
        let body = self.block()?;
        let span = self.span(start, body.span.end);
        Ok(match crate::ast::gives_value(&body, &label) {
            true => Node::new(Kind::Loop, label, vec![body]).at(span),
            false => Node::new(Kind::While, "", vec![always, body]).at(span),
        })
    }

    /// The statements that end in `;`, up to it: an assignment, a jump, or an
    /// expression, which is returned as it is.
    pub(super) fn simple_stmt(&mut self) -> R<Node> {
        let start = self.cur().start;
        match self.peek() {
            T::Return => {
                self.bump()?;
                let mut kids = Vec::new();
                if !matches!(self.peek(), T::Semi | T::Comma | T::RBrace | T::RParen) {
                    kids.push(self.expr(0)?);
                }
                return Ok(Node::new(Kind::Return, "", kids).at(self.span(start, self.last_end)));
            }
            T::Break | T::Continue => {
                let kind = if *self.peek() == T::Break {
                    Kind::Break
                } else {
                    Kind::Continue
                };
                self.bump()?;
                let mut label = String::new();
                if let T::Label(name) = self.peek() {
                    label = name.clone();
                    self.bump()?;
                }
                let mut kids = Vec::new();
                let is_over = matches!(self.peek(), T::Semi | T::Comma | T::RBrace | T::Eof);
                if kind == Kind::Break && !is_over {
                    kids.push(self.ranged()?);
                }
                return Ok(Node::new(kind, label, kids).at(self.span(start, self.last_end)));
            }
            _ => {}
        }
        let mut target = self.expr(0)?;
        if *self.peek() == T::Assign || compound(self.peek()).is_some() {
            target = habits::place_of(target);
        }
        let op = match self.peek() {
            T::Assign => "",
            t => match compound(t) {
                Some(op) => op,
                // `not x`, `x and y` and the like.
                None if matches!(&target.kind, Kind::Var)
                    && matches!(target.val.as_str(), "not" | "and" | "or" | "elif") =>
                {
                    self.pos -= 1;
                    self.toks[self.pos].t = T::Ident(target.val);
                    let hint = self.slip().unwrap_or_default().to_string();
                    return self.err("E0002", hint);
                }
                None => return Ok(target),
            },
        };
        let is_place = |n: &Node| matches!(n.kind, Kind::Var | Kind::Index | Kind::Field);
        let places = match target.kind {
            Kind::StructLit if is_tuple(&target.val) && op.is_empty() => {
                target.kids.iter().map(|part| &part.kids[0]).collect()
            }
            _ => vec![&target],
        };
        if !places.into_iter().all(is_place) {
            return self.err(
                "E0002",
                "only a variable, a field or an element can be assigned to".to_string(),
            );
        }
        self.bump()?;
        let value = habits::copied(self.ranged()?);
        let span = self.span(start, value.span.end);
        if target.kind == Kind::StructLit {
            let mut kids: Vec<Node> = target.kids.into_iter().flat_map(|part| part.kids).collect();
            kids.push(value);
            return Ok(Node::new(Kind::AssignTuple, "", kids).at(span));
        }
        if target.kind != Kind::Var {
            return Ok(Node::new(Kind::AssignIndex, op, vec![target, value]).at(span));
        }
        let name = target.val.clone();
        let value = if op.is_empty() {
            value
        } else {
            Node::new(Kind::Binary, op, vec![target, value]).at(span)
        };
        Ok(Node::new(Kind::Assign, name, vec![value]).at(span))
    }

    fn let_stmt(&mut self, start: u32) -> R<Node> {
        self.bump()?;
        let mutable = self.eat(&T::Mut)?;
        let has_pattern = matches!(self.peek2(), T::LParen | T::LBrace);
        if matches!(self.peek(), T::Ident(_)) && has_pattern {
            return self.let_else(start);
        }
        let has_parts = matches!(self.peek(), T::LParen | T::LBracket);
        if has_parts && mutable {
            return self.err(
                "E0002",
                "`mut` stands before each variable that changes: `let (mut a, b) = ..`".to_string(),
            );
        }
        let name = self.names(true)?;
        let ty = if self.eat(&T::Colon)? {
            self.ty()?
        } else {
            let p = self.last_end;
            Node::new(Kind::Type, "_", vec![]).at(self.span(p, p))
        };
        self.expect(T::Assign)?;
        let mut init = self.for_type(ty.ty.get(), Self::ranged)?;
        // `let x = m.entry(k).or_insert(1);` is a name for the place it is in then.
        if init.kind == Kind::Call && matches!(init.val.as_str(), ".or_insert" | ".or_insert_with")
        {
            let place = Node::new(Kind::Index, "", init.kids[..2].to_vec()).at(init.span);
            let lent = Node::new(Kind::Ref, "&mut", vec![place]).at(init.span);
            let (_, end) = self.expect(T::Semi)?;
            let span = self.span(start, end);
            self.after
                .push(Node::new(Kind::Let, name, vec![ty, lent]).at(span));
            return Ok(Node::new(Kind::ExprStmt, "", vec![init]).at(span));
        }
        // `&v[a..b]` is a copy of that part.
        let is_part = |n: &Node| n.kind == Kind::Index && n.kids[1].kind == Kind::Range;
        if init.kind == Kind::Ref && is_part(&init.kids[0]) {
            init = habits::looked_at(init);
        }
        if init.val == ".bytes" && !mutable && !has_parts && self.is_only_indexed(&name) {
            init = Node::new(Kind::Ref, "&", init.kids).at(init.span);
        }
        if mutable {
            init = habits::copied(init);
        }
        let mut ty = ty;
        if let Some(written) = ty.ty.get().filter(|_| init.kind != Kind::Ref) {
            // `let s: &str = "text";`
            ty = Node::new(Kind::Type, habits::kept(written).name(), vec![]).at(ty.span);
            ty.ty.set(habits::kept(written));
        }
        if self.lent_until == self.last_end {
            let span = init.span;
            init = Node::new(Kind::Ref, "&", vec![init]).at(span);
        }
        if mutable && self.is_iterated(&name) && init.val != ".to_deque" {
            let span = init.span;
            let list = habits::looked_at(init);
            init = Node::new(Kind::Call, ".to_deque", vec![list]).at(span);
        }
        let (_, end) = self.expect(T::Semi)?;
        let kind = match (has_parts, mutable) {
            (true, _) => Kind::LetTuple,
            (_, true) => Kind::LetMut,
            _ => Kind::Let,
        };
        Ok(Node::new(kind, name, vec![ty, init]).at(self.span(start, end)))
    }

    /// Reads the value of a variable of type `wanted`.
    fn for_type<X>(&mut self, wanted: Option<Ty>, f: impl FnOnce(&mut Self) -> R<X>) -> R<X> {
        let before = std::mem::replace(&mut self.wanted, wanted);
        let r = f(self);
        self.wanted = before;
        r
    }

    /// A new variable, `(a, b)` for the parts of a tuple or `[a, b]` for the elements of a
    /// list, as text. With `can_change` a part can have a `mut` before it.
    pub(super) fn names(&mut self, can_change: bool) -> R<String> {
        self.nested(|p| {
            p.skip_borrow()?;
            let is_list = p.eat(&T::LBracket)?;
            if !is_list && !p.eat(&T::LParen)? {
                return Ok(p.ident("a variable name")?.0);
            }
            let close = if is_list { T::RBracket } else { T::RParen };
            let mut parts = Vec::new();
            p.list(&close, |p| {
                let mutable = can_change && p.eat(&T::Mut)?;
                let part = p.names(can_change)?;
                parts.push(match mutable && names::parts(&part).is_none() {
                    true => format!("mut {part}"),
                    false => part,
                });
                Ok(())
            })?;
            if is_list && !parts.is_empty() {
                return Ok(format!("[{}]", parts.join(", ")));
            }
            if tuple_name(parts.len()).is_none() {
                return p.err("E0002", super::tuple_size(parts.len()));
            }
            Ok(format!("({})", parts.join(", ")))
        })
    }

    /// The tuple of the variables that `text` names, or the one variable.
    fn named(&self, text: &str, span: Span) -> R<Node> {
        let Some(parts) = names::parts(text) else {
            return Ok(Node::new(Kind::Var, text, vec![]).at(span));
        };
        let values = parts
            .into_iter()
            .map(|p| self.named(p, span))
            .collect::<R<Vec<Node>>>()?;
        match tuple(values) {
            Ok(n) => Ok(n.at(span)),
            Err(count) => self.err("E0002", super::tuple_size(count)),
        }
    }

    /// `let some(x) = value else { .. };` is `let x = match value { some(x) => x, _ => { .. } };`,
    /// and `let some((a, b)) = ..` is `let (a, b) = match value { some((a, b)) => (a, b), .. };`
    fn let_else(&mut self, start: u32) -> R<Node> {
        let pattern = self.pattern()?;
        let bound = crate::ast::binding(&pattern);
        let name = names::kept(bound.iter().map(|b| b.val.as_str()));
        if name == "()" {
            return self.err(
                "E0002",
                "this `let` gives nothing a name; use `if let` or `match`".to_string(),
            );
        }
        let names_at = pattern.span;
        self.expect(T::Assign)?;
        let value = habits::as_option(self.expr(0)?);
        // Without an `else` the pattern has to fit any value, as `Reverse(x)` does.
        let otherwise = match self.eat(&T::Else)? {
            true => Some(self.block()?),
            false => None,
        };
        let (_, end) = self.expect(T::Semi)?;
        let span = self.span(start, end);
        // `let Some(x) = list.get_mut(i) else { .. };`
        let (mut pattern, mut value, mut name) = (pattern, value, name);
        if let (Some((key, list)), [inside]) = (habits::place_to_change(&value), &pattern.kids[..])
        {
            if pattern.val == "some" && inside.kind == Kind::Bind {
                let (at, place) = habits::named_place(inside, &list);
                self.after.push(place.at(span));
                pattern.kids = vec![Node::new(Kind::Bind, at.clone(), vec![]).at(names_at)];
                (value, name) = (key, at);
            }
        }
        let bound = self.named(&name, names_at)?;
        let take = Node::new(Kind::Block, "", vec![bound]).at(names_at);
        let mut arms = vec![
            value,
            Node::new(Kind::Arm, "", vec![pattern, take]).at(span),
        ];
        arms.extend(otherwise.map(|b| self.otherwise(b)));
        let init = Node::new(Kind::Match, "", arms).at(span);
        let ty = Node::new(Kind::Type, "_", vec![]).at(names_at);
        let kind = match is_tuple(&name) {
            true => Kind::LetTuple,
            false => Kind::Let,
        };
        Ok(Node::new(kind, name, vec![ty, init]).at(span))
    }

    /// The arm `_ => { .. }`.
    fn otherwise(&self, body: Node) -> Node {
        let span = body.span;
        let any = Node::new(Kind::Pattern, "_", vec![]).at(span);
        Node::new(Kind::Arm, "", vec![any, body]).at(span)
    }

    fn header_expr(&mut self) -> R<Node> {
        self.in_header(true, |p| p.expr(0))
    }

    /// `if cond { } else { }`, as a statement or a value. `if let` is the `match`
    /// it stands for.
    pub(super) fn if_stmt(&mut self) -> R<Node> {
        self.nested(Self::if_inner)
    }

    fn if_inner(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::If)?;
        if self.eat(&T::Let)? {
            let pattern = self.pattern()?;
            self.expect(T::Assign)?;
            let mut value = habits::as_option(self.header_expr()?);
            let mut then = self.block()?;
            let mut pattern = pattern;
            if let Some((key, list)) = habits::place_to_change(&value) {
                if habits::changed_where_it_is(&mut pattern, &mut then, &list) {
                    value = key;
                }
            }
            let otherwise = if self.eat(&T::Else)? {
                match self.else_part()? {
                    e if e.kind == Kind::Block => e,
                    e => {
                        let span = e.span;
                        Node::new(Kind::Block, "", vec![e]).at(span)
                    }
                }
            } else {
                let p = self.last_end;
                Node::new(Kind::Block, "", vec![]).at(self.span(p, p))
            };
            let span = self.span(start, self.last_end);
            let arm = Node::new(Kind::Arm, "", vec![pattern, then]).at(span);
            let arms = vec![value, arm, self.otherwise(otherwise)];
            return Ok(Node::new(Kind::Match, "", arms).at(span));
        }
        let cond = self.header_expr()?;
        let then = self.block()?;
        let mut kids = vec![cond, then];
        if self.eat(&T::Else)? {
            kids.push(match self.else_part()? {
                e if matches!(e.kind, Kind::Block | Kind::If) => e,
                e => {
                    let span = e.span;
                    Node::new(Kind::Block, "", vec![e]).at(span)
                }
            });
        }
        Ok(Node::new(Kind::If, "", kids).at(self.span(start, self.last_end)))
    }

    /// What follows `else`: a block, or another `if`.
    fn else_part(&mut self) -> R<Node> {
        if *self.peek() == T::If {
            self.if_stmt()
        } else {
            self.block()
        }
    }

    /// `while cond { }`; `while let` is a loop around the `match` it stands for.
    fn while_stmt(&mut self) -> R<Node> {
        let (start, after) = self.expect(T::While)?;
        if self.eat(&T::Let)? {
            let pattern = self.pattern()?;
            self.expect(T::Assign)?;
            let mut value = self.header_expr()?;
            let mut body = self.block()?;
            let mut pattern = pattern;
            if let Some((key, list)) = habits::place_to_change(&value) {
                if habits::changed_where_it_is(&mut pattern, &mut body, &list) {
                    value = key;
                }
            }
            let span = self.span(start, self.last_end);
            let leave = Node::new(Kind::Break, "", vec![]).at(span);
            let leave = Node::new(Kind::Block, "", vec![leave]).at(span);
            let arm = Node::new(Kind::Arm, "", vec![pattern, body]).at(span);
            let arms = vec![value, arm, self.otherwise(leave)];
            let step = Node::new(Kind::Match, "", arms).at(span);
            let always = Node::new(Kind::Bool, "true", vec![]).at(self.span(start, after));
            let body = Node::new(Kind::Block, "", vec![step]).at(span);
            return Ok(Node::new(Kind::While, "", vec![always, body]).at(span));
        }
        let cond = self.header_expr()?;
        let body = self.block()?;
        let end = body.span.end;
        Ok(Node::new(Kind::While, "", vec![cond, body]).at(self.span(start, end)))
    }

    /// `for i in a..b { }`, `for x in items { }`, `for i, x in items { }`, and with the
    /// parts of a tuple `for (a, b) in items { }` and `for i, (a, b) in items { }`
    fn for_stmt(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::For)?;
        let mut names = self.names(false)?;
        if self.eat(&T::Comma)? {
            names = format!("{names}, {}", self.names(false)?);
        }
        self.expect(T::In)?;
        let items = self.header_expr()?;
        let (names, items) = habits::changed_in_loop(names, items);
        let inclusive = *self.peek() == T::DotDotEq;
        if !inclusive && *self.peek() != T::DotDot {
            let body = self.block()?;
            let end = body.span.end;
            let mut n =
                Node::new(Kind::ForEach, names, vec![items, body]).at(self.span(start, end));
            super::settle::plain_loop(&mut n);
            return Ok(n);
        }
        if names.contains(',') {
            return self.err(
                "E0002",
                "a loop over a range of numbers has one variable".to_string(),
            );
        }
        self.bump()?;
        // `for i in 1.. {` goes on until something leaves it.
        let to = match *self.peek() == T::LBrace && !inclusive {
            true => Node::new(Kind::Var, "i64::MAX", vec![]).at(items.span),
            false => self.header_expr()?,
        };
        let body = self.block()?;
        let end = body.span.end;
        let kind = match inclusive {
            true => Kind::ForThrough,
            false => Kind::ForRange,
        };
        Ok(Node::new(kind, names, vec![items, to, body]).at(self.span(start, end)))
    }

    /// `match value { pattern => { .. } .. }`, as a statement or a value.
    pub(super) fn match_expr(&mut self) -> R<Node> {
        self.nested(Self::match_inner)
    }

    fn match_inner(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::Match)?;
        let mut kids = vec![self.header_expr()?];
        self.expect(T::LBrace)?;
        // A look at the first arm says what the value is.
        if matches!(self.peek(), T::Ident(w) if matches!(habits::variant(w), "some" | "none")) {
            let value = habits::as_option(kids.swap_remove(0));
            kids.push(value);
        }
        let mut end_comments = Vec::new();
        let end = self.in_header(false, |p| {
            while *p.peek() != T::RBrace {
                if *p.peek() == T::Eof {
                    return p.err(
                        "E0002",
                        "expected `}` to close the match, found end of input".to_string(),
                    );
                }
                kids.push(p.arm()?);
            }
            end_comments = p.take_comments();
            Ok(p.expect(T::RBrace)?.1)
        })?;
        if let Some((key, list)) = habits::place_to_change(&kids[0]) {
            // `some(x)` finds the position, and `x` is what is there.
            let is_simple = |arm: &Node| {
                arm.kids[0].kids.is_empty()
                    || arm.kids.len() == 2 && {
                        let p = &arm.kids[0];
                        p.val == "some" && matches!(&p.kids[..], [k] if k.kind == Kind::Bind)
                    }
            };
            if kids[1..].iter().all(is_simple) {
                kids[0] = key;
                for arm in &mut kids[1..] {
                    if let [pattern, body] = arm.kids.as_mut_slice() {
                        habits::changed_where_it_is(pattern, body, &list);
                    }
                }
            }
        }
        Ok(Node::new(Kind::Match, "", kids)
            .at(self.span(start, end))
            .with_end_comments(end_comments))
    }

    /// `pattern | pattern => { .. }`; instead of a block an expression or a jump
    /// followed by a comma will do.
    pub(super) fn arm(&mut self) -> R<Node> {
        self.commented(Self::bare_arm)
    }

    fn bare_arm(&mut self) -> R<Node> {
        let start = self.cur().start;
        self.eat(&T::Pipe)?;
        let mut kids = self.patterns()?;
        let also = std::mem::take(&mut self.also);
        kids.extend(self.guard()?);
        for cond in also {
            let span = cond.span;
            let both = match kids.pop() {
                Some(mut g) if g.kind == Kind::Guard => {
                    let all = vec![cond, g.kids.swap_remove(0)];
                    Node::new(Kind::Binary, "&&", all).at(span)
                }
                before => {
                    kids.extend(before);
                    cond
                }
            };
            kids.push(Node::new(Kind::Guard, "", vec![both]).at(span));
        }
        self.expect(T::FatArrow)?;
        let body = if *self.peek() == T::LBrace {
            let b = self.block()?;
            self.eat(&T::Comma)?;
            b
        } else {
            let s = match self.peek() {
                T::If => self.if_stmt()?,
                T::Match => self.match_expr()?,
                _ => self.simple_stmt()?,
            };
            if !matches!(self.peek(), T::RBrace | T::Eof) {
                self.expect(T::Comma)?;
            }
            self.tails |= crate::ast::is_value(&s);
            let span = s.span;
            Node::new(Kind::Block, "", vec![s]).at(span)
        };
        let end = body.span.end;
        kids.push(body);
        Ok(Node::new(Kind::Arm, "", kids).at(self.span(start, end)))
    }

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
        let mut all = vec![self.pattern()?];
        while self.eat(&T::Pipe)? {
            all.push(self.pattern()?);
        }
        Ok(all)
    }

    pub(super) fn pattern(&mut self) -> R<Node> {
        let start = self.cur().start;
        self.skip_borrow()?;
        if *self.peek() == T::LParen {
            let mut n = self.tuple_pattern()?;
            n.kind = Kind::Pattern;
            return Ok(n);
        }
        if matches!(self.peek(), T::Ident(_)) && *self.peek2() == T::At {
            let mut named = self.named_pattern()?;
            named.kind = Kind::Pattern;
            return Ok(named);
        }
        if let T::Ident(_) = self.peek() {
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
            if self.eat(&T::LParen)? {
                end = self.list(&T::RParen, |p| {
                    binds.push(p.inner_pattern()?);
                    Ok(())
                })?;
            }
            let name = habits::variant(&name);
            return Ok(Node::new(Kind::Pattern, name, binds).at(self.span(start, end)));
        }
        let from = self.literal()?;
        let is_open = *self.peek() == T::DotDot;
        if !is_open && *self.peek() != T::DotDotEq {
            return Ok(from);
        }
        self.bump()?;
        let mut to = self.literal()?;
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
    fn inner_pattern(&mut self) -> R<Node> {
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

    /// `n @ 1..=9` is `n` with the condition that it is one of these.
    fn named_pattern(&mut self) -> R<Node> {
        let (name, start, end) = self.ident("a variable name")?;
        self.expect(T::At)?;
        let what = self.inner_pattern()?;
        let span = self.span(start, self.last_end);
        let value = Node::new(Kind::Var, name.clone(), vec![]).at(span);
        self.also.push(super::exprs::fits(value, vec![what], span));
        Ok(Node::new(Kind::Bind, name, vec![]).at(self.span(start, end)))
    }

    fn one_inner_pattern(&mut self) -> R<Node> {
        self.skip_borrow()?;
        let start = self.cur().start;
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
    fn tuple_pattern(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::LParen)?;
        let mut parts = Vec::new();
        let end = self.list(&T::RParen, |p| {
            parts.push(p.inner_pattern()?);
            Ok(())
        })?;
        let span = self.span(start, end);
        // `Err(())`: there is nothing to look at.
        if parts.is_empty() {
            return Ok(Node::new(Kind::Bind, "_", vec![]).at(span));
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

    /// A literal in a pattern.
    fn literal(&mut self) -> R<Node> {
        let start = self.cur().start;
        let negative = self.eat(&T::Minus)?;
        self.negated = negative;
        // What is matched says of what type it is.
        if let T::Typed(digits, _) = self.peek() {
            let digits = T::Int(digits.clone());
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
            return Ok(text.at(self.span(start, end)));
        }
        let n = self.primary()?;
        if !negative {
            return Ok(n);
        }
        let end = n.span.end;
        Ok(Node::new(Kind::Unary, "-", vec![n]).at(self.span(start, end)))
    }
}
