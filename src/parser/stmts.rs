//! Statements, blocks and patterns.

use crate::ast::{Kind, Node, Span};
use crate::lexer::{Token, T};

use super::exprs::tuple;
use super::handles::{hold_lock, is_star, unstarred, with_lock};
use super::opened::{gives_names, has_capital, Apart};
use super::{changes, elements, habits, sockets, targets, Parser, R};
use crate::names;
use crate::types::{is_tuple, tuple_name, Ty};

/// The tree has one form for `x = x + y` and `x += y`, which is the second. Where a type has a
/// function for each, the first one starts from a copy of `x`. Numbers have neither, so where
/// one is added that is done only in a program with such a function `with_numbers`.
fn told_from_compound(name: &str, mut value: Node, with_numbers: bool) -> Node {
    let is_number = |n: &Node| matches!(n.kind, Kind::Int | Kind::Float);
    let is_it = value.kind == Kind::Binary
        && matches!(value.kids.as_slice(), [x, y]
            if x.kind == Kind::Var && x.val == name && (with_numbers || !is_number(y)));
    if is_it {
        let span = value.kids[0].span;
        let own = value.kids.remove(0);
        let copy = Node::new(Kind::Call, "clone", vec![own]).at(span);
        value.kids.insert(0, copy);
    }
    value
}

/// The operator of `a += b`, for the tokens that have one.
pub(super) fn compound(t: &T) -> Option<&'static str> {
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

/// Whether a `break` or a `continue` without a label leaves the block.
fn jumps_out(n: &Node, is_inner: bool) -> bool {
    match n.kind {
        Kind::Lambda => false,
        Kind::Break | Kind::Continue => n.val.is_empty() && !is_inner,
        Kind::While | Kind::ForRange | Kind::ForThrough | Kind::ForEach | Kind::Loop => {
            n.kids.iter().any(|k| jumps_out(k, true))
        }
        _ => n.kids.iter().any(|k| jumps_out(k, is_inner)),
    }
}

/// `A(x) | B(x) => ..` as an arm for each of the patterns, if they give names to anything.
pub(super) fn one_each(arm: Node) -> Vec<Node> {
    let count = crate::ast::patterns(&arm).len();
    if count < 2 || !crate::ast::patterns(&arm).iter().any(gives_names) {
        return vec![arm];
    }
    let one = |i: usize| {
        let mut kids = vec![arm.kids[i].clone()];
        kids.extend(arm.kids[count..].iter().cloned());
        let own = Node::new(Kind::Arm, "", kids).at(arm.span);
        match i {
            0 => Node {
                comments: arm.comments.clone(),
                ..own
            },
            _ => own,
        }
    };
    (0..count).map(one).collect()
}

/// The place a `match` is about, lent if a pattern has a `ref`, and to be changed if there is
/// a `mut` after that.
fn lent_if(lends: Option<bool>, value: Node) -> Node {
    match lends.filter(|_| habits::is_place(&value)) {
        Some(true) => changes::lent(value),
        Some(false) => {
            let span = value.span;
            Node::new(Kind::Ref, "&", vec![value]).at(span)
        }
        None => value,
    }
}

/// The same for a `match` whose patterns all have a `ref`, if they name anything: what was made
/// on the spot is only looked at then, and stays until the statement is over.
fn lent_whole(lends: Option<bool>, takes: bool, value: Node) -> Node {
    let is_new = matches!(value.kind, Kind::Call | Kind::StructLit);
    if lends != Some(false) || takes || !is_new {
        return lent_if(lends, value);
    }
    let span = value.span;
    Node::new(Kind::Ref, "&", vec![value]).at(span)
}

/// How many names a pattern gives to what it finds.
fn names_in(p: &Node) -> usize {
    let bound = crate::ast::binding(p);
    let names = bound.iter().flat_map(|b| names::all(&b.val));
    names.filter(|n| *n != "_").count()
}

/// What is made on the spot in `&make().part`, and whether only a part of it is lent.
fn lent_of_new(n: &mut Node) -> Option<(&mut Node, bool)> {
    if n.kind != Kind::Ref {
        return None;
    }
    let mut at = &mut n.kids[0];
    let mut is_part = false;
    while matches!(at.kind, Kind::Field | Kind::Index) {
        at = &mut at.kids[0];
        is_part = true;
    }
    matches!(at.kind, Kind::Call | Kind::StructLit).then_some((at, is_part))
}

/// Gives the fields of a name the form they have in the tree, `name.field` as one name.
fn join_fields(n: &mut Node) {
    if !matches!(n.kind, Kind::Field | Kind::Index) {
        return;
    }
    join_fields(&mut n.kids[0]);
    if n.kind == Kind::Field {
        let span = n.span;
        let base = n.kids.swap_remove(0);
        *n = super::exprs::field(base, &n.val).at(span);
    }
}

/// Whether something is made in an expression only to be looked at: `f(&make())`.
fn makes_something(n: &Node) -> bool {
    let is_plain = |k: &Node| matches!(k.kind, Kind::Int | Kind::Str | Kind::Lambda);
    let is_made = |k: &Node| !habits::is_place(k) && !is_plain(k);
    let looks = n.kind == Kind::Ref || n.kind == Kind::Field || n.val.starts_with('.');
    looks && n.kids.first().is_some_and(is_made)
        || n.kind != Kind::Lambda && n.kids.iter().any(makes_something)
}

/// Whether one of the statements declares a variable.
fn declares(stmts: &[Node]) -> bool {
    let is_let = |s: &Node| matches!(s.kind, Kind::Let | Kind::LetMut | Kind::LetTuple);
    stmts.iter().any(is_let)
}

/// Whether a statement makes something that goes away with it, although it stands where the
/// value of a block does: `return f(&make());` and `match make() { .. };`
fn makes_for_itself(s: &Node) -> bool {
    let is_about_new = |n: &Node| {
        let value = n.kids.first().filter(|_| n.kind == Kind::Match);
        value.is_some_and(|v| v.kind != Kind::Int && !habits::is_place(v))
    };
    match s.kind {
        Kind::Return => makes_something(s) || s.kids.first().is_some_and(is_about_new),
        _ => is_about_new(s),
    }
}

/// Puts a statement into a block of its own: `{ statement }`.
fn apart(s: &mut Node) {
    let span = s.span;
    let new = |kind, val: &str, kids| Node::new(kind, val, kids).at(span);
    let comments = std::mem::take(&mut s.comments);
    let inner = std::mem::replace(s, new(Kind::Block, "", vec![]));
    let any = new(Kind::Pattern, "_", vec![]);
    let arm = new(Kind::Arm, "", vec![any, new(Kind::Block, "", vec![inner])]);
    let kids = vec![new(Kind::Int, "0", vec![]), arm];
    *s = new(Kind::Match, "", kids).with_comments(comments);
}

/// Notes which blocks end in a call without `;` that something is made for: where nobody takes
/// its value, that goes away after the variables of the block. With a `;` it goes first.
pub(super) fn note_lasts(n: &mut Node) {
    n.kids.iter_mut().for_each(note_lasts);
    if n.kind != Kind::Block || !declares(&n.kids) {
        return;
    }
    let is_one = |s: &&mut Node| s.kind == Kind::Call && makes_something(s);
    if let Some(last) = n.kids.last_mut().filter(is_one) {
        let span = last.span;
        let comments = std::mem::take(&mut last.comments);
        let value = std::mem::replace(last, Node::new(Kind::Block, "", vec![]));
        *last = Node::new(Kind::ExprStmt, crate::ast::LAST, vec![value])
            .at(span)
            .with_comments(comments);
    }
}
/// `*(if left { &mut a } else { &mut b }) += 1` as the assignment in each of the ways. `None` when
/// a way ends in something else, or when it shows that the value is worked out later than in Rust.
fn assign_to_chosen(mut chosen: Node, op: &str, value: &Node, span: Span) -> Option<Node> {
    fn in_block(block: &mut Node, op: &str, value: &Node, span: Span) -> Option<()> {
        let end = block.kids.pop()?;
        let made = match end.kind {
            Kind::If | Kind::Match => in_ways(end, op, value, span)?,
            Kind::Ref if end.val == "&mut" => {
                let place = end.kids.into_iter().next()?;
                match place.kind {
                    Kind::Var => {
                        let name = place.val.clone();
                        let value = match op {
                            "" => value.clone(),
                            _ => Node::new(Kind::Binary, op, vec![place, value.clone()]).at(span),
                        };
                        Node::new(Kind::Assign, name, vec![value]).at(span)
                    }
                    Kind::Field | Kind::Index | Kind::Call => {
                        Node::new(Kind::AssignIndex, op, vec![place, value.clone()]).at(span)
                    }
                    _ => return None,
                }
            }
            _ => return None,
        };
        block.kids.push(made);
        Some(())
    }
    fn in_ways(mut n: Node, op: &str, value: &Node, span: Span) -> Option<Node> {
        if n.kind == Kind::If && n.kids.len() < 3 {
            return None;
        }
        for way in &mut n.kids[1..] {
            match way.kind {
                Kind::Arm => in_block(way.kids.last_mut()?, op, value, span)?,
                Kind::Block => in_block(way, op, value, span)?,
                _ => {
                    let inner = std::mem::replace(way, Node::new(Kind::Block, "", vec![]));
                    *way = in_ways(inner, op, value, span)?;
                }
            }
        }
        Some(n.at(span))
    }
    let acts = crate::template::acts;
    if acts(value) && chosen.kids[..1].iter().any(acts) {
        return None;
    }
    chosen = in_ways(chosen, op, value, span)?;
    Some(chosen)
}

impl Parser {
    /// `lent_if` for a value that was read just now.
    fn lent_if(&self, lends: Option<bool>, value: Node) -> R<Node> {
        self.is_no_copy(lends, &value)?;
        Ok(lent_if(lends, value))
    }

    /// `lent_whole` for a value that was read just now.
    fn lent_whole(&self, lends: Option<bool>, takes: bool, value: Node) -> R<Node> {
        self.is_no_copy(lends, &value)?;
        Ok(lent_whole(lends, takes, value))
    }

    /// `*e.get_mut()` is a copy by now, see `star`, and a change through `ref mut` would get lost.
    fn is_no_copy(&self, lends: Option<bool>, value: &Node) -> R<()> {
        if lends == Some(true) && value.kind == Kind::Call && value.val == "clone" {
            let msg = "`ref mut` does not reach into what a function lends; give the part a name: `let part = &mut e.get_mut().0;`";
            return self.err("E0002", msg.to_string());
        }
        Ok(())
    }

    pub(super) fn block(&mut self) -> R<Node> {
        self.nested(|p| p.in_header(false, Self::block_inner))
    }

    fn block_inner(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::LBrace)?;
        let known = self.known.len();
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
            let around = std::mem::take(&mut self.before);
            let s = self.stmt()?;
            stmts.extend(self.made_before.take());
            stmts.push(self.after_entries(s));
            stmts.append(&mut self.after);
            self.before = around;
        }
        self.known.truncate(known);
        if self.beside.ends && self.ended_at == self.last_end && declares(&stmts) {
            if let Some(last) = stmts.last_mut().filter(|s| makes_for_itself(s)) {
                apart(last);
            }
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
            // A block for its own sake.
            T::LBrace => self.primary()?,
            T::Ident(w) if w == "unsafe" && *self.peek2() == T::LBrace => self.primary()?,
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
                self.ended_at = self.last_end;
                let s = match crate::ast::is_value(&s) {
                    true => match changes::as_loop(&s, self.beside.maps) {
                        Some(each) => {
                            self.tails = true;
                            each
                        }
                        None => Node::new(Kind::ExprStmt, "", vec![s]),
                    },
                    false => s,
                };
                return Ok(s.at(self.span(start, end)));
            }
        };
        // `match value { .. }.unwrap();`
        let is_value = matches!(node.kind, Kind::If | Kind::Match);
        if is_value && matches!(self.peek(), T::Dot | T::Question) {
            let whole = self.postfix_of(node)?;
            if matches!(self.peek(), T::RBrace | T::Eof) {
                self.tails = true;
                return Ok(whole);
            }
            let (_, end) = self.expect(T::Semi)?;
            // What was called on it may have said nothing.
            if matches!(whole.kind, Kind::If | Kind::Match) {
                return Ok(whole);
            }
            let span = self.span(start, end);
            return Ok(Node::new(Kind::ExprStmt, "", vec![whole]).at(span));
        }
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
        if matches!(node.kind, Kind::If | Kind::Match) && self.eat(&T::Semi)? {
            self.ended_at = self.last_end;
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
            T::LBrace => return self.labeled_block(label, start),
            _ => {
                let msg = "a label stands before `loop`, `while`, `for` or a block".to_string();
                return self.err("E0002", msg);
            }
        };
        let span = self.span(start, node.span.end);
        Ok(match node.kind {
            Kind::Loop => node.at(span),
            _ => Node::new(Kind::Labeled, label, vec![node]).at(span),
        })
    }

    /// `'found: { .. break 'found value; .. value }` is a loop that ends after its first round.
    fn labeled_block(&mut self, label: String, start: u32) -> R<Node> {
        let mut body = self.block()?;
        if jumps_out(&body, false) {
            let msg = "in a block with a label say which loop a `break` or a `continue` is for: `break 'name;`";
            return self.err("E0002", msg.to_string());
        }
        let span = self.span(start, body.span.end);
        let is_branch = |n: &Node| matches!(n.kind, Kind::If | Kind::Match | Kind::Loop);
        let last = body.kids.pop();
        let gives = crate::ast::gives_value(&body, &label);
        let last = match last {
            Some(value) if crate::ast::is_value(&value) || gives && is_branch(&value) => {
                Node::new(Kind::Break, label.as_str(), vec![value]).at(span)
            }
            other => {
                body.kids.extend(other);
                Node::new(Kind::Break, label.as_str(), vec![]).at(span)
            }
        };
        body.kids.push(last);
        if crate::ast::gives_value(&body, &label) {
            return Ok(Node::new(Kind::Loop, label, vec![body]).at(span));
        }
        let always = Node::new(Kind::Bool, "true", vec![]).at(span);
        let round = Node::new(Kind::While, "", vec![always, body]).at(span);
        Ok(Node::new(Kind::Labeled, label, vec![round]).at(span))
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
                if *self.peek() == T::LParen && *self.peek2() == T::RParen {
                    self.bump()?;
                    self.bump()?;
                }
                if !matches!(self.peek(), T::Semi | T::Comma | T::RBrace | T::RParen) {
                    kids.push(self.ranged()?);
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
        let is_there = *self.peek() == T::Star;
        let starred = self.starred_in_tuple();
        // Before the block of a loop `a..b` belongs to the loop.
        let mut target = match self.header {
            true => self.expr(0)?,
            false => self.ranged()?,
        };
        if *self.peek() == T::Assign || compound(self.peek()).is_some() {
            target = self.assigned(changes::place_of(target));
            // `*list.last_mut().unwrap() = x`
            if target.kind == Kind::Call && target.val == "clone" && target.kids.len() == 1 {
                target = changes::place_of(target.kids.swap_remove(0));
            }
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
        let is_place = |n: &Node| {
            let is_call = matches!(n.kind, Kind::Call | Kind::Try)
                && !matches!(&*n.val, "some" | "ok" | "err");
            matches!(n.kind, Kind::Var | Kind::Index | Kind::Field) || is_call || is_star(n)
        };
        let places = match target.kind {
            Kind::StructLit if is_tuple(&target.val) && op.is_empty() => {
                target.kids.iter().map(|part| &part.kids[0]).collect()
            }
            _ => vec![&target],
        };
        let is_chosen = matches!(target.kind, Kind::If | Kind::Match) && is_there;
        if is_chosen {
            self.bump()?;
            let value = habits::looked_at(self.ranged()?);
            let span = self.span(start, value.span.end);
            if let Some(chosen) = assign_to_chosen(target, op, &value, span) {
                return Ok(chosen);
            }
            let msg = "which place gets this value is chosen here; work the value out first, `let value = ..;`, and let each way end in a `&mut`";
            return self.err("E0002", msg.to_string());
        }
        if !places.into_iter().all(is_place) {
            return self.err(
                "E0002",
                "only a variable, a field or an element can be assigned to".to_string(),
            );
        }
        self.bump()?;
        // `text += &more` only looks at what it adds.
        let value = match op.is_empty() {
            true => self.ranged()?,
            false => habits::looked_at(self.ranged()?),
        };
        let cursor = self
            .cursor(&target.val)
            .filter(|_| target.kind == Kind::Var);
        let is_cursor = cursor == Some("&mut");
        let value = match (value.kind, cursor) {
            (Kind::Ref, _) => value,
            // `at = next;` stands for another place, `*at = next;` changes what is there.
            (_, Some(how)) if op.is_empty() && !is_there => {
                self.tails = true;
                targets::as_places(value, how)
            }
            // `at = node.next.as_ref();`
            _ if self.lent_until == self.last_end && op.is_empty() => {
                let span = value.span;
                Node::new(Kind::Ref, "&", vec![value]).at(span)
            }
            _ => value,
        };
        self.tails |= value.kind == Kind::Ref;
        let span = self.span(start, value.span.end);
        if target.kind == Kind::StructLit {
            self.tails |= !self.known.is_empty();
            if let Some(all) = self.tuple_of_places(&starred, &target, &value, span)? {
                return Ok(all);
            }
            let mut kids: Vec<Node> = target.kids.into_iter().flat_map(|part| part.kids).collect();
            kids.push(value);
            return Ok(Node::new(Kind::AssignTuple, "", kids).at(span));
        }
        if target.kind != Kind::Var || is_cursor && is_there {
            return Ok(Node::new(Kind::AssignIndex, op, vec![target, value]).at(span));
        }
        if target.val == "_" && op.is_empty() {
            // `_ = f();` is `let _ = f();`
            let ty = Node::new(Kind::Type, "_", vec![]).at(target.span);
            return Ok(Node::new(Kind::Let, "_", vec![ty, value]).at(span));
        }
        let name = target.val.clone();
        let value = if op.is_empty() {
            match self.beside.assigns {
                true => told_from_compound(&name, value, self.beside.assigns_number),
                false => value,
            }
        } else {
            Node::new(Kind::Binary, op, vec![target, value]).at(span)
        };
        Ok(Node::new(Kind::Assign, name, vec![value]).at(span))
    }

    /// Whether the type that comes next is `Vec<&T>` or `Option<&T>`.
    fn holds_looks(&self) -> bool {
        let at = |i: usize| self.toks.get(self.pos + i).map(|t| &t.t);
        let is_one = matches!(at(0), Some(T::Ident(w)) if w == "Vec" || w == "Option");
        is_one && at(1) == Some(&T::Lt) && at(2) == Some(&T::Amp)
    }

    fn let_stmt(&mut self, start: u32) -> R<Node> {
        self.bump()?;
        let mutable = self.eat(&T::Mut)?;
        match self.is_pattern_ahead() {
            true => self.let_else(start),
            false => self.let_names(start, mutable),
        }
    }

    /// A `let` with the names that come next: `a`, `(a, b)` or `[a, b]`.
    fn let_names(&mut self, start: u32, mutable: bool) -> R<Node> {
        let may_leave = std::mem::take(&mut self.may_leave);
        if matches!(self.peek(), T::LParen | T::LBracket) && mutable {
            return self.err(
                "E0002",
                "`mut` stands before each variable that changes: `let (mut a, b) = ..`".to_string(),
            );
        }
        let name = match mutable && self.is_self_again() {
            true => self.path("a variable name")?.0,
            false => self.names(true)?,
        };
        let has_parts = names::parts(&name).is_some();
        let lends = std::mem::take(&mut self.lends);
        self.arrays.clear();
        let is_typed = self.eat(&T::Colon)?;
        self.written = None;
        let mut exact = None;
        let looks = self.beside.copies && self.holds_looks();
        let ty = if is_typed {
            let mut ty = self.ty()?;
            exact = self.written.or(ty.ty.get());
            self.note_written(&name);
            if looks {
                // Whether these are places or copies, the value says.
                let any = Ty::named("_");
                let open = match ty.ty.get() {
                    Some(Ty::Vec(_)) => Some(Ty::Vec(any.leak())),
                    Some(Ty::Named(of, [_])) => Some(Ty::with_args(of, &[any])),
                    _ => None,
                };
                if let Some(open) = open {
                    ty = Node::new(Kind::Type, open.name(), vec![]).at(ty.span);
                    ty.ty.set(open);
                }
            }
            ty
        } else {
            let p = self.last_end;
            Node::new(Kind::Type, "_", vec![]).at(self.span(p, p))
        };
        self.note_reader(&name, ty.ty.get(), &[]);
        // `let x;` gets its value later.
        if *self.peek() == T::Semi && !has_parts {
            let (_, end) = self.expect(T::Semi)?;
            let span = self.span(start, end);
            self.hides(&name);
            let unset = Node::new(Kind::Call, crate::ast::UNSET, vec![]).at(span);
            return Ok(Node::new(Kind::LetMut, name, vec![ty, unset]).at(span));
        }
        // `let (a, b);` is one of these for each.
        if *self.peek() == T::Semi && has_parts && !is_typed {
            let (_, end) = self.expect(T::Semi)?;
            let span = self.span(start, end);
            self.hides(&name);
            let unset = |name: &str| {
                let value = Node::new(Kind::Call, crate::ast::UNSET, vec![]).at(span);
                Node::new(Kind::LetMut, name, vec![ty.clone(), value]).at(span)
            };
            let mut all = names::all(&name).filter(|n| *n != "_").map(unset);
            if let Some(first) = all.next() {
                self.after.extend(all);
                return Ok(first);
            }
        }
        self.expect(T::Assign)?;
        let arrays = std::mem::take(&mut self.arrays);
        let of_this = habits::DefaultFor::new(exact, arrays, self.lambdas);
        let outer = self.default_for.replace(of_this);

        let is_element = self.ends_in_element();
        let is_of_rust = is_element && self.has_iterator();
        let is_array = self.is_plain_array();
        // `let n = *at;` is a copy of what is there.
        let is_there = *self.peek() == T::Star;
        let init = self.for_type(ty.ty.get(), Self::ranged)?;
        if !is_typed {
            self.note_value(&name, &init, is_array);
        }
        let mut init = self.lent_if(lends, init)?;
        if let Some(Ty::Arr(_, count)) = ty.ty.get().map(Ty::target) {
            init = super::lengths::as_array(init, count);
        } else if names::is_list(&name) {
            // `let [a, b] = part.try_into().unwrap();`
            let count = names::parts(&name).map_or(0, |parts| parts.len());
            init = super::lengths::as_array(init, count as u32);
        }
        // `let n = *m.entry(k).or_default();`: the number that is there now.
        if is_there && *self.peek() == T::Semi {
            let span = init.span;
            // The star is kept where there are handles.
            let has_star = init.kind == Kind::Unary && init.val == "*";
            let place = if has_star { &init.kids[0] } else { &init };
            if habits::gives_entry(place) {
                let place = if has_star { init.kids.remove(0) } else { init };
                init = habits::call(".clone", vec![place]).at(span);
            }
        }
        let is_opened = self.beside.ends && self.is_opened(&name);
        self.stays_apart(&mut init, has_parts || is_opened);
        self.not_too_early(&init)?;
        self.default_for = outer;
        let ty = match self.sized_type(&init).filter(|_| ty.val == "_") {
            Some(sized) => {
                let node = Node::new(Kind::Type, sized.name(), vec![]).at(ty.span);
                node.ty.set(sized);
                node
            }
            None => ty,
        };
        let is_known = ty
            .ty
            .get()
            .is_some_and(|t| !matches!(t, Ty::Named("option" | "_", _)));
        let is_used = || self.is_used_as_value(&name) && !self.is_used_as_option(&name, is_of_rust);
        if is_known || ty.ty.get().is_none() && is_element && is_used() {
            init = habits::as_element(init);
        }
        if is_element && habits::gives_element(&init) {
            let is_option = matches!(ty.ty.get(), Some(Ty::Named("option", _)));
            if is_option || self.is_used_as_option(&name, is_of_rust) {
                init = habits::as_option(init);
            }
        }
        let has_capital = has_capital(&name);
        if name.starts_with('[') && !has_capital && self.eat(&T::Else)? {
            init = self.of_length(&name, init)?;
        }
        // `&v[a..b]` is a copy of that part, and `&[1, 2]` is a list of its own.
        let is_new = |n: &Node| match n.kind {
            Kind::Index => n.kids[1].kind == Kind::Range && init.val == "&",
            // `Name` of `struct Name;`
            Kind::Var => {
                let name = n.val.rsplit("::").next().unwrap_or(&n.val);
                let is_type = name.starts_with(|c: char| c.is_ascii_uppercase());
                is_type && name.contains(|c: char| c.is_ascii_lowercase())
            }
            Kind::Call | Kind::StructLit => init.val == "&",
            kind => matches!(kind, Kind::ArrayLit | Kind::ArrayRepeat),
        };
        // A variable that gets other parts later only looks at this one, see `settle`.
        let is_part = init.kind == Kind::Ref && changes::is_part(&init.kids[0]);
        let is_first = mutable && (is_part || crate::ast::is_empty_part(&init));
        let mut name = name;
        if init.kind == Kind::Ref && !is_first && is_new(&init.kids[0]) {
            if name == "_" && self.beside.ends {
                // `let _ = &make();` keeps what was made as long as a variable would.
                name = self.name_to_keep();
            }
            init = habits::looked_at(init);
        }
        // The bytes of a text that has a place are read where they lie; `b"text"` has none.
        let of_place =
            init.val == ".bytes" && init.kids.first().is_some_and(|t| t.kind != Kind::Str);
        if of_place && !mutable && !has_parts && self.is_only_indexed(&name) {
            init = Node::new(Kind::Ref, "&", init.kids).at(init.span);
            self.seen_as_bytes.push(name.clone());
        }
        let mut moves = None;
        if mutable {
            init = self.moves_from(&name, init, is_there);
            let is_place = habits::is_place(&init) && !is_there;
            moves = is_place.then(|| self.moves_on(&name)).flatten();
            // Whether it is a copy shows when the whole function is read.
            self.tails |= init.kind == Kind::Ref || moves.is_some();
        }
        let is_lent = init.kind == Kind::Ref && init.val == "&mut";
        let moves = (mutable && is_lent || moves == Some("&mut")).then_some("&mut");
        let mut ty = ty;
        // `let n = match .. { .. }; *n += 1;`: another name for a place.
        let is_chosen = matches!(init.kind, Kind::Var | Kind::If | Kind::Match | Kind::Loop);
        let is_plain = ty.val == "_" && !mutable && !has_parts && !is_there;
        if is_chosen && is_plain && self.is_changed_there(&name) {
            ty = Node::new(Kind::Type, "&mut _", vec![]).at(ty.span);
            ty.ty.set(Ty::Ref(Ty::named("_").leak(), true));
        }
        if let Some(ends) = self.ends.take().filter(|_| ty.val == "_" && has_parts) {
            ty = Node::new(Kind::Type, ends.name(), vec![]).at(ty.span);
            ty.ty.set(ends);
        }
        if let Some(written) = ty.ty.get().filter(|_| init.kind != Kind::Ref) {
            // `let s: &str = "text";`
            let of_let = match has_parts {
                // It is taken apart at once, and needs no room.
                true => habits::on_the_heap(habits::kept(written)),
                false => habits::array_or_list(habits::kept(written)),
            };
            ty = Node::new(Kind::Type, of_let.name(), vec![]).at(ty.span);
            ty.ty.set(of_let);
        }
        if self.lent_until == self.last_end {
            self.tails |= mutable;
            let span = init.span;
            init = Node::new(Kind::Ref, "&", vec![init]).at(span);
        }
        // In a program with a `next` of its own that can be called as well.
        let is_list = habits::is_list(&init)
            || init.kind == Kind::Range
            || self.is_far(&init)
            || self.chain_until == self.last_end && !self.beside.iter;
        let is_asked = mutable
            && (is_list || !self.beside.next)
            && (self.is_iterated(&name) || is_list && self.is_asked_in_part(&name));
        if is_asked && self.is_far(&init) {
            init = super::far::asked(init);
        }
        self.note_far(&name, &init);
        // What never ends cannot be a list: it stays what gives its values one by one.
        let ends = !habits::is_lazy(&init, false);
        self.note_lazy(&name, !ends);
        // `let t = r.clone();` goes on where `r` is.
        let is_copy = |n: &Node| match n.kind {
            Kind::Call if matches!(&*n.val, "clone" | ".clone") => n.kids[0].kind == Kind::Var,
            kind => kind == Kind::Var,
        };
        let of = match init.kind {
            Kind::Call if is_copy(&init) => &init.kids[0].val,
            _ => &init.val,
        };
        let from = self.handed_out.iter().find(|(known, _)| known == of);
        let from = from.filter(|_| is_copy(&init)).map(|(_, until)| *until);
        self.handed_out.retain(|(known, _)| *known != name);
        if let Some(until) = from {
            self.handed_out.push((name.clone(), until));
        }
        if is_asked && ends {
            let rest = &self.toks[self.pos..];
            let end = rest.iter().position(|t| t.t == T::Fn).unwrap_or(rest.len());
            self.one_by_one.retain(|(_, until)| *until > self.pos);
            self.one_by_one.push((name.clone(), self.pos + end));
            if init.val != ".to_deque" {
                self.handed_out.push((name.clone(), self.pos + end));
            }
        }
        if is_asked && ends && !matches!(&*init.val, ".to_deque" | ".peekable") {
            let span = init.span;
            let list = habits::looked_at(init);
            init = Node::new(Kind::Call, ".to_deque", vec![list]).at(span);
        }
        // Names alone fit any value, so what follows an `else` is never done.
        if (has_parts || may_leave || has_capital) && self.eat(&T::Else)? {
            let otherwise = self.block()?;
            if has_capital {
                let (_, end) = self.expect(T::Semi)?;
                let span = self.span(start, end);
                let pattern = self.pattern_of(&name, span);
                return self.taken_apart(vec![pattern], init, Some(otherwise), span);
            }
            self.leaves = may_leave.then_some(otherwise);
        }
        let (_, end) = self.expect(T::Semi)?;
        if has_parts && ty.val == "_" {
            if let Some(each) = self.targets_apart(&name, &init, self.span(start, end)) {
                let mut each = each.into_iter();
                if let Some(first) = each.next() {
                    self.after.extend(each);
                    return Ok(first);
                }
            }
        }
        match has_parts {
            true => self.hides(&name),
            false => self.declares_name(&name, is_lent.then_some(None), moves),
        }
        let kind = match (has_parts, mutable) {
            (true, _) => Kind::LetTuple,
            (_, true) => Kind::LetMut,
            _ => Kind::Let,
        };
        Ok(Node::new(kind, name, vec![ty, init]).at(self.span(start, end)))
    }

    /// Whether what a variable stands for is changed later in the function: `*n += 1;`
    pub(super) fn is_changed_there(&self, name: &str) -> bool {
        let pieces = self.meant_later(name);
        let mut places = pieces.iter().flat_map(|piece| piece.windows(4));
        places.any(|w| {
            let starts = matches!(w[0].t, T::Semi | T::LBrace | T::RBrace | T::FatArrow);
            let is_it = matches!(&w[2].t, T::Ident(n) if n.split('.').next() == Some(name));
            let is_changed = w[3].t == T::Assign || compound(&w[3].t).is_some();
            starts && w[1].t == T::Star && is_it && is_changed
        })
    }

    /// How the variable comes to stand for another place later in the function, if it does:
    /// `at = &mut node.next;`, `at = if left { &a } else { &b };`
    fn moves_on(&self, name: &str) -> Option<&'static str> {
        let mut pieces = self.meant_later(name).into_iter();
        pieces.find_map(|piece| Self::moves_in(piece, name))
    }

    fn moves_in(rest: &[Token], name: &str) -> Option<&'static str> {
        rest.windows(2).enumerate().find_map(|(i, w)| {
            let is_it = matches!(&w[0].t, T::Ident(n) if n == name) && w[1].t == T::Assign;
            let value = rest.get(i + 2..).filter(|_| is_it)?;
            let has_ways = matches!(value.first()?.t, T::If | T::Match);
            // Up to its own `;`, and not the first one in a way.
            let mut open = 0;
            let value = value.iter().map(|t| &t.t).take_while(|t| {
                match t {
                    T::LBrace => open += 1,
                    T::RBrace => open -= 1,
                    _ => {}
                }
                open > 0 || open == 0 && **t != T::Semi
            });
            let value: Vec<&T> = value.collect();
            let starts = |at: usize| {
                let begins = |t: &T| matches!(t, T::LBrace | T::FatArrow | T::Semi);
                *value[at] == T::Amp && (at == 0 || has_ways && begins(value[at - 1]))
            };
            let at = (0..value.len()).find(|at| starts(*at))?;
            Some(match value.get(at + 1) {
                Some(T::Mut) => "&mut",
                _ => "&",
            })
        })
    }

    /// What follows the `else` of `let [a, b] = list else { .. };`: the list if it has as many
    /// elements as there are names, which is
    /// `match list { parts if len(parts) == 2 => parts, _ => { .. } }`.
    fn of_length(&mut self, names: &str, list: Node) -> R<Node> {
        let otherwise = self.block()?;
        let span = self.span(list.span.start, self.last_end);
        let count = names::parts(names).map_or(0, |parts| parts.len());
        let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
        let parts = || new(Kind::Var, "parts", vec![]);
        let length = new(Kind::Call, "len", vec![parts()]);
        let wanted = new(Kind::Int, &count.to_string(), vec![]);
        let fits = new(Kind::Binary, "==", vec![length, wanted]);
        let arm = vec![
            new(Kind::Pattern, "parts", vec![]),
            new(Kind::Guard, "", vec![fits]),
            new(Kind::Block, "", vec![parts()]),
        ];
        let arms = vec![
            habits::copied(list),
            new(Kind::Arm, "", arm),
            self.otherwise(otherwise),
        ];
        Ok(new(Kind::Match, "", arms))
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
            // `()` is a value that there is nothing to say about, and `(x)` is `x`.
            if parts.is_empty() {
                return Ok("_".to_string());
            }
            let before = p.pos.checked_sub(2).map(|at| &p.toks[at].t);
            if parts.len() == 1 && before != Some(&T::Comma) {
                return Ok(parts.swap_remove(0));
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
        let patterns = self.patterns()?;
        let lends = std::mem::take(&mut self.lends);
        if *self.peek() == T::Colon {
            return self.let_typed(start, patterns, lends);
        }
        self.expect(T::Assign)?;
        let mut value = self.expr(0)?;
        self.stays_apart(&mut value, true);
        let value = self.lent_if(lends, habits::as_matched(self.as_option(value)))?;
        // Without an `else` the pattern has to fit any value, as `Reverse(x)` does.
        let otherwise = match self.eat(&T::Else)? {
            true => Some(self.block()?),
            false => None,
        };
        let (_, end) = self.expect(T::Semi)?;
        self.taken_apart(patterns, value, otherwise, self.span(start, end))
    }

    /// `let Point { x, .. }: Point = value;` is `let x: Point = value;`, which says the type of
    /// the value, and `let Point { x, .. } = x;`.
    fn let_typed(&mut self, start: u32, patterns: Vec<Node>, lends: Option<bool>) -> R<Node> {
        let whole = match self.name_of_whole(&patterns[0]) {
            none if none == "_" => self.name_to_keep(),
            whole => whole,
        };
        self.pos -= 1;
        self.toks[self.pos].t = T::Ident(whole.clone());
        self.may_leave = true;
        let first = self.let_names(start, false)?;
        let otherwise = self.leaves.take();
        let span = first.span;
        let value = Node::new(Kind::Var, whole, vec![]).at(span);
        let value = self.lent_if(lends, value)?;
        let apart = self.taken_apart(patterns, value, otherwise, span)?;
        self.after.push(apart);
        Ok(first)
    }

    /// The name of a variable that only keeps what was made on the spot.
    pub(super) fn name_to_keep(&mut self) -> String {
        self.kept += 1;
        format!("_kept_by_let_{}", self.kept)
    }

    /// Whether something is taken out of the variable below where it stands for a value that
    /// was lent: `match name {`, `if let Some(x) = name {`, `for x in name {`.
    fn is_opened(&self, name: &str) -> bool {
        let rest = &self.toks[self.pos..];
        let end = rest.iter().position(|t| t.t == T::Fn).unwrap_or(rest.len());
        rest[..end].windows(3).any(|w| {
            let is_it = matches!(&w[1].t, T::Ident(own) if own == name);
            is_it && w[2].t == T::LBrace && matches!(w[0].t, T::Match | T::Assign | T::In)
        })
    }

    /// `let r = &make().part;` keeps all that was made as long as its variables. In a program
    /// where that shows it has a variable of its own. What is lent as a whole has one already,
    /// unless it is taken apart.
    fn stays_apart(&mut self, value: &mut Node, has_parts: bool) {
        let new = lent_of_new(value).filter(|(_, is_part)| *is_part || has_parts);
        let Some((new, _)) = new.filter(|_| self.beside.ends) else {
            return;
        };
        let span = new.span;
        let name = self.name_to_keep();
        let place = Node::new(Kind::Var, name.as_str(), vec![]).at(span);
        let made = std::mem::replace(new, place);
        let ty = Node::new(Kind::Type, "_", vec![]).at(span);
        self.made_before = Some(Node::new(Kind::Let, name, vec![ty, made]).at(span));
        if let Some(lent) = value.kids.first_mut() {
            join_fields(lent);
        }
    }

    /// The value of a `match`, which `value.as_ref()` leaves where it is. That shows if it has a
    /// function `drop`.
    fn left_there(&self, value: Node) -> Node {
        let is_seen = self.beside.ends && self.seen_until == self.last_end;
        lent_whole(is_seen.then_some(false), false, value)
    }

    /// `let` with patterns that give the same names.
    fn taken_apart(
        &mut self,
        patterns: Vec<Node>,
        value: Node,
        otherwise: Option<Node>,
        span: Span,
    ) -> R<Node> {
        let pattern = &patterns[0];
        let bound = crate::ast::binding(pattern);
        let name = names::kept(bound.iter().map(|b| b.val.as_str()));
        let changing: Vec<String> = bound.iter().flat_map(|b| names::changing(&b.val)).collect();
        if name == "()" {
            return Ok(self.only_looked_at(patterns, value, otherwise, span));
        }
        let names_at = pattern.span;
        let bound = self.named(&name, names_at)?;
        let changing = changing.iter().filter(|_| value.kind != Kind::Ref);
        let name = changing.fold(name, |all, one| names::with_mut(&all, one));
        let take = Node::new(Kind::Block, "", vec![bound]).at(names_at);
        let is_list = patterns.iter().any(crate::ast::asks_for_elements);
        let otherwise = match otherwise {
            Some(block) => Some(self.otherwise(block)),
            None => is_list.then(|| self.no_other_length(span)),
        };
        let mut arms = vec![value];
        arms.extend(Self::arms_of(patterns, take, span));
        arms.extend(otherwise);
        let init = Node::new(Kind::Match, "", arms).at(span);
        let is_one = crate::names::parts(&name).is_none();
        let ty = match is_one && self.is_changed_there(&name) {
            true => {
                let place = Node::new(Kind::Type, "&mut _", vec![]).at(names_at);
                place.ty.set(Ty::Ref(Ty::named("_").leak(), true));
                place
            }
            false => Node::new(Kind::Type, "_", vec![]).at(names_at),
        };
        let (kind, name) = match names::variable(&name) {
            (one, true) => (Kind::LetMut, one),
            (all, _) if is_tuple(all) => (Kind::LetTuple, all),
            (one, _) => (Kind::Let, one),
        };
        self.hides(name);
        Ok(Node::new(kind, name, vec![ty, init]).at(span))
    }

    /// `let Shape::Dot = shape else { .. };` gives nothing a name, so it is a `match` whose other
    /// arm leaves. One that always fits only works the value out.
    fn only_looked_at(
        &self,
        patterns: Vec<Node>,
        value: Node,
        otherwise: Option<Node>,
        span: Span,
    ) -> Node {
        let Some(otherwise) = otherwise else {
            let ty = Node::new(Kind::Type, "_", vec![]).at(span);
            return Node::new(Kind::Let, "_", vec![ty, value]).at(span);
        };
        let nothing = Node::new(Kind::Block, "", vec![]).at(span);
        let mut arms = vec![value];
        arms.extend(Self::arms_of(patterns, nothing, span));
        arms.push(self.otherwise(otherwise));
        Node::new(Kind::Match, "", arms).at(span)
    }

    /// The arms with these patterns and this body.
    fn arms_of(mut patterns: Vec<Node>, body: Node, span: Span) -> Vec<Node> {
        patterns.push(body);
        one_each(Node::new(Kind::Arm, "", patterns).at(span))
    }

    /// The arm `_ => { .. }`.
    fn otherwise(&self, body: Node) -> Node {
        let span = body.span;
        let any = Node::new(Kind::Pattern, "_", vec![]).at(span);
        Node::new(Kind::Arm, "", vec![any, body]).at(span)
    }

    fn header_expr(&mut self) -> R<Node> {
        let mut n = unstarred(self.in_header(true, |p| p.expr(0))?);
        if n.kind == Kind::Ref {
            let inner = unstarred(n.kids.swap_remove(0));
            n.kids.push(inner);
        }
        Ok(n)
    }

    /// `if cond { } else { }`, as a statement or a value. `if let` is the `match`
    /// it stands for.
    pub(super) fn if_stmt(&mut self) -> R<Node> {
        self.nested(Self::if_inner)
    }

    fn if_inner(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::If)?;
        if self.eat(&T::Let)? {
            // Its braces are its own, also where those of a block come next.
            let refs = self.refs;
            let patterns = self.in_header(false, Self::patterns)?;
            let takes = patterns.iter().map(names_in).sum::<usize>() > self.refs - refs;
            let lends = std::mem::take(&mut self.lends);
            self.expect(T::Assign)?;
            let value = self.header_expr()?;
            let value = self.left_there(value);
            let mut value = self.as_option(value);
            let held = hold_lock(&mut value);
            let value = self.lent_whole(lends, takes, habits::as_matched(value))?;
            let known = self.known.len();
            self.hides_bound(&patterns);
            let then = self.block()?;
            self.known.truncate(known);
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
            let mut arms = vec![value];
            arms.extend(Self::arms_of(patterns, then, span));
            arms.push(self.otherwise(otherwise));
            return Ok(with_lock(held, Node::new(Kind::Match, "", arms).at(span)));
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
    pub(super) fn while_stmt(&mut self) -> R<Node> {
        let (start, after) = self.expect(T::While)?;
        if self.eat(&T::Let)? {
            let refs = self.refs;
            let patterns = self.in_header(false, Self::patterns)?;
            let takes = patterns.iter().map(names_in).sum::<usize>() > self.refs - refs;
            let lends = std::mem::take(&mut self.lends);
            self.expect(T::Assign)?;
            let value = self.header_expr()?;
            let mut value = self.left_there(value);
            let held = hold_lock(&mut value);
            let value = self.lent_whole(lends, takes, habits::as_matched(value))?;
            let known = self.known.len();
            self.hides_bound(&patterns);
            let body = self.block()?;
            self.known.truncate(known);
            let span = self.span(start, self.last_end);
            let leave = Node::new(Kind::Break, "", vec![]).at(span);
            let leave = Node::new(Kind::Block, "", vec![leave]).at(span);
            let mut arms = vec![value];
            arms.extend(Self::arms_of(patterns, body, span));
            arms.push(self.otherwise(leave));
            let step = with_lock(held, Node::new(Kind::Match, "", arms).at(span));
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
    pub(super) fn for_stmt(&mut self) -> R<Node> {
        let known = self.known.len();
        let each = self.for_inner();
        self.known.truncate(known);
        each
    }

    fn for_inner(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::For)?;
        // What the body takes apart: `for Point { x, y } in points { .. }`
        let mut apart = Vec::new();
        let mut names = self.loop_names(&mut apart)?;
        if self.eat(&T::Comma)? {
            names = format!("{names}, {}", self.loop_names(&mut apart)?);
        }
        let lends = std::mem::take(&mut self.lends);
        let changing = names::changing(&names);
        let names = names.replace("mut ", "");
        self.expect(T::In)?;
        let made_reader = self.sockets && sockets::says_reader(&self.toks[self.pos..]);
        let items = self.header_expr()?;
        self.hides(&names);
        for (pattern, _) in &apart {
            self.hides_bound(std::slice::from_ref(pattern));
        }
        let mut items = lent_if(lends.filter(|changes| *changes), items);
        // `for x in receiver.iter()` leaves the receiver where it is, and `list.iter()` a list
        // whose elements show when they go away, or are counted.
        if self.has_channels || self.beside.ends || self.keeps_stars {
            let of = match self.counted_until == self.last_end {
                true => &mut items.kids[0],
                false => &mut items,
            };
            let is_iter =
                self.iter_until == self.last_end && (self.iter_lends || self.has_channels);
            if (is_iter || self.counted_until == self.last_end) && habits::is_place(of) {
                let (kind, val) = (Kind::Ref, "&");
                let list = std::mem::replace(of, Node::new(kind, val, vec![]).at(of.span));
                of.kids.push(list);
            }
        }
        // The same with a list that a function lends.
        if self.seen_until == self.last_end && items.kind != Kind::Ref {
            let span = items.span;
            items = Node::new(Kind::Ref, "&", vec![items]).at(span);
        }
        let is_counted = items.val == ".enumerate" && self.ends_in_iter_enumerate();
        if let Some(list) = items.kids.first_mut().filter(|_| is_counted) {
            if habits::is_place(list) {
                let place = std::mem::replace(list, Node::new(Kind::Block, "", vec![]));
                let span = place.span;
                *list = Node::new(Kind::Ref, "&", vec![place]).at(span);
            }
        }
        if elements::in_loop(&names, &items, None).is_some() {
            let mut body = self.body_of(&changing, &mut apart)?;
            if let Some((names, mut positions, places)) =
                elements::in_loop(&names, &items, Some(&body))
            {
                if let Some(list) = elements::list_of(&items.kids).filter(|_| self.beside.maps) {
                    elements::of_list(&mut positions, &list);
                }
                body.kids.splice(0..0, places);
                let span = self.span(start, body.span.end);
                let mut each = Node::new(Kind::ForEach, names, vec![positions, body]).at(span);
                super::settle::plain_loop(&mut each, self.beside.maps);
                return Ok(each);
            }
        }
        let (names, items) = changes::changed_in_loop(names, items);
        let is_own = self.functions.iter().any(|f| f == "values");
        let (names, items) = match self.has_cells && !is_own {
            true => changes::values_in_loop(names, items),
            false => (names, items),
        };
        let inclusive = *self.peek() == T::DotDotEq;
        let has_readers = self.sockets || !self.readers.is_empty();
        if has_readers && !inclusive && !names.contains(['(', ',']) {
            if let Some((step, count)) = sockets::pieces(&items, &self.readers, made_reader) {
                let body = self.body_of(&changing, &mut apart)?;
                let span = self.span(start, body.span.end);
                return Ok(sockets::one_by_one(&names, step, count, body, span));
            }
        }
        if !inclusive && *self.peek() != T::DotDot {
            let body = self.body_of(&changing, &mut apart)?;
            let end = body.span.end;
            if changing.is_empty() {
                if let Some(all) = changes::for_each_place(&names, &items, &body) {
                    return Ok(all.at(self.span(start, end)));
                }
            }
            let mut n =
                Node::new(Kind::ForEach, names, vec![items, body]).at(self.span(start, end));
            super::settle::plain_loop(&mut n, self.beside.maps);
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
        let is_open = *self.peek() == T::LBrace && !inclusive;
        let of_chars = is_open && items.kind == Kind::Char;
        let to = match is_open {
            true if of_chars => Node::new(Kind::Char, "\u{10FFFF}", vec![]).at(items.span),
            true => Node::new(Kind::Var, "i64::MAX", vec![]).at(items.span),
            false => self.header_expr()?,
        };
        let body = self.body_of(&changing, &mut apart)?;
        let end = body.span.end;
        let kind = match inclusive || of_chars {
            true => Kind::ForThrough,
            false => Kind::ForRange,
        };
        Ok(Node::new(kind, names, vec![items, to, body]).at(self.span(start, end)))
    }

    /// Whether `.iter().enumerate()` was read just now.
    fn ends_in_iter_enumerate(&self) -> bool {
        // `.enumerate()` are four tokens.
        let before = self.pos.checked_sub(5).map(|at| self.toks[at].end);
        before.is_some_and(|end| end == self.seen_until)
    }

    fn loop_names(&mut self, apart: &mut Vec<Apart>) -> R<String> {
        self.skip_borrow()?;
        if self.is_pattern_ahead() {
            return self.in_header(false, |p| p.loop_pattern(apart));
        }
        Ok(match self.eat(&T::Mut)? {
            true => format!("mut {}", self.names(false)?),
            false => self.names(true)?,
        })
    }

    /// The body of a loop. A variable of the loop that changes, as in `for mut x in items`, is
    /// one of the body that starts with that value: `let mut x = x;`.
    fn body_of(&mut self, changing: &[String], apart: &mut Vec<Apart>) -> R<Node> {
        let mut body = self.block()?;
        self.taken_apart_in(&mut body, std::mem::take(apart));
        let span = body.span;
        let own = changing.iter().map(|name| {
            let ty = Node::new(Kind::Type, "_", vec![]).at(span);
            let value = Node::new(Kind::Var, name.as_str(), vec![]).at(span);
            Node::new(Kind::LetMut, name.as_str(), vec![ty, value]).at(span)
        });
        body.kids.splice(0..0, own);
        Ok(body)
    }

    /// `match value { pattern => { .. } .. }`, as a statement or a value.
    pub(super) fn match_expr(&mut self) -> R<Node> {
        self.nested(Self::match_inner)
    }

    fn match_inner(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::Match)?;
        let value = self.header_expr()?;
        let mut kids = vec![self.left_there(value)];
        let said_str = self.said_str == Some(self.pos);
        let held = hold_lock(&mut kids[0]);
        self.expect(T::LBrace)?;
        // A look at the first arm says what the value is.
        if matches!(self.peek(), T::Ident(w) if matches!(habits::variant(w), "some" | "none")) {
            let mut value = habits::as_matched(kids.swap_remove(0));
            if said_str {
                value = habits::call(".as_text", vec![value]);
            }
            kids.push(value);
        }
        let mut end_comments = Vec::new();
        let takes = std::mem::take(&mut self.takes);
        let end = self.in_header(false, |p| {
            while *p.peek() != T::RBrace {
                if *p.peek() == T::Eof {
                    return p.err(
                        "E0002",
                        "expected `}` to close the match, found end of input".to_string(),
                    );
                }
                kids.extend(one_each(p.arm()?));
            }
            end_comments = p.take_comments();
            Ok(p.expect(T::RBrace)?.1)
        })?;
        let lends = std::mem::take(&mut self.lends);
        let value = kids.remove(0);
        let takes = std::mem::replace(&mut self.takes, takes);
        kids.insert(0, lent_whole(lends, takes, value));
        let whole = Node::new(Kind::Match, "", kids)
            .at(self.span(start, end))
            .with_end_comments(end_comments);
        Ok(with_lock(held, whole))
    }

    /// `pattern | pattern => { .. }`; instead of a block an expression or a jump
    /// followed by a comma will do.
    pub(super) fn arm(&mut self) -> R<Node> {
        self.commented(Self::bare_arm)
    }

    fn bare_arm(&mut self) -> R<Node> {
        let start = self.cur().start;
        self.eat(&T::Pipe)?;
        let refs = self.refs;
        let mut kids = self.patterns()?;
        let known = self.known.len();
        self.hides_bound(&kids);
        self.takes |= kids.iter().map(names_in).sum::<usize>() > self.refs - refs;
        let lends = std::mem::take(&mut self.lends);
        kids.extend(self.guard()?);
        self.expect(T::FatArrow)?;
        let body = if *self.peek() == T::LBrace {
            let b = self.block()?;
            self.eat(&T::Comma)?;
            b
        } else if *self.peek() == T::LParen && *self.peek2() == T::RParen {
            // `_ => ()` does nothing.
            let (_, start, _) = self.bump()?;
            self.bump()?;
            if !matches!(self.peek(), T::RBrace | T::Eof) {
                self.expect(T::Comma)?;
            }
            Node::new(Kind::Block, "", vec![]).at(self.span(start, self.last_end))
        } else {
            let s = match self.peek() {
                T::If => self.if_stmt()?,
                T::Match => self.match_expr()?,
                T::For => self.for_stmt()?,
                T::While => self.while_stmt()?,
                _ => self.simple_stmt()?,
            };
            if !matches!(self.peek(), T::RBrace | T::Eof) {
                self.expect(T::Comma)?;
            }
            self.tails |= crate::ast::is_value(&s);
            let span = s.span;
            Node::new(Kind::Block, "", vec![s]).at(span)
        };
        self.known.truncate(known);
        let end = body.span.end;
        kids.push(body);
        // For the `match` around it.
        self.lends = lends;
        Ok(Node::new(Kind::Arm, "", kids).at(self.span(start, end)))
    }
}
