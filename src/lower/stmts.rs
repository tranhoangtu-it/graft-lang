//! Statements and blocks.

use super::exprs::{acts, is_place, Spot};
use super::flow::{can_leave, Var};
use super::values::Place;
use super::{internal, Lowerer, R};
use crate::ast::{Kind, Node};
use crate::check;
use crate::ir::{Expr, Local, Stmt};
use crate::types::{Ty, BIG};

/// Where the value of an `if` or a `match` goes.
pub(super) struct Want {
    pub(super) ty: Ty,
    pub(super) locals: Vec<Local>,
}

/// Whether the text that `n` gives can be the one at `path` itself, and not only one that
/// was made with its help.
fn is_part_of(n: &Node, path: &str) -> bool {
    match n.kind {
        Kind::Var => check::overlap(&n.val, path),
        Kind::Field | Kind::Index | Kind::Ref => is_part_of(&n.kids[0], path),
        Kind::Call | Kind::Binary | Kind::Str => false,
        _ => n.kids.iter().any(|k| is_part_of(k, path)),
    }
}

/// What a `string` variable has added to it by an assignment such as
/// `s = s + a + b;`, when that can be done where it is.
fn added(s: &Node) -> Option<Vec<&Node>> {
    let mut parts = Vec::new();
    let mut n = &s.kids[0];
    while n.kind == Kind::Binary && n.val == "+" {
        parts.push(&n.kids[1]);
        n = &n.kids[0];
    }
    // The first one is added as it is, even if it is the variable. After that the variable
    // can be somewhere else.
    let stays = parts.len() == 1 || !parts.iter().any(|p| is_part_of(p, &s.val));
    let fits = n.kind == Kind::Var
        && n.val == s.val
        && !parts.is_empty()
        && !parts.iter().any(|p| can_leave(p))
        && stays;
    parts.reverse();
    fits.then_some(parts)
}

/// Whether a value of this type is a number that `+=` and the like change by themselves.
fn is_number(ty: Ty) -> bool {
    ty.is_whole() || ty.has_point() || ty.is_wide() || ty == Ty::Bool
}

/// The operators that have a form with `=`.
fn is_arithmetic(op: &str) -> bool {
    matches!(
        op,
        "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^" | "<<" | ">>"
    )
}

/// Whether the variable that is declared here comes to stand for parts of lists, or the value
/// is one that such a variable gets.
pub(super) fn is_of_parts(n: &Node) -> bool {
    matches!(n.target.get(), Some(Ty::Named(check::OF_PARTS, _)))
}

impl<'a> Lowerer<'a> {
    /// A block whose value nobody takes.
    pub(super) fn block(&mut self, b: &'a Node) -> R<()> {
        self.block_from(b, 0)
    }

    /// The same without the first statements of the block.
    pub(super) fn block_from(&mut self, b: &'a Node, first: usize) -> R<()> {
        let mark = self.vars.len();
        self.frames.push(mark);
        let last = b.kids.last().filter(|s| self.gives_back(s));
        let until = b.kids.len() - usize::from(last.is_some());
        self.stmts(&b.kids[first..until], &b.kids, mark)?;
        if let Some(last) = last.filter(|_| !self.flow.stopped) {
            self.ends_block = last.kind == Kind::Match;
            match last.kind {
                Kind::ExprStmt => self.run(&last.kids[0])?,
                Kind::Match | Kind::Return => self.stmt(last)?,
                _ => self.run(last)?,
            }
        }
        self.leave(mark)?;
        self.frames.pop();
        Ok(())
    }

    /// The first `statements` of a block with `all` of these, whose variables start at `mark`.
    fn stmts(&mut self, statements: &'a [Node], all: &'a [Node], mark: usize) -> R<()> {
        for (i, s) in statements.iter().enumerate() {
            if self.flow.stopped {
                break;
            }
            let first = self.vars.len();
            self.frames.push(first);
            self.stmt(s)?;
            self.frames.pop();
            for v in &mut self.vars[first..] {
                if v.is_part {
                    v.until = check::last_use(all, i + 1, &s.val).or(Some(i));
                }
            }
            self.end_parts(mark, |v| v.until == Some(i))?;
        }
        Ok(())
    }

    /// The value a block ends in.
    pub(super) fn block_value(&mut self, b: &'a Node, ty: Ty) -> R<Vec<Expr>> {
        let mark = self.vars.len();
        let Some((last, before)) = b.kids.split_last() else {
            return internal("a block without a value");
        };
        self.frames.push(mark);
        self.stmts(before, &b.kids, mark)?;
        let ends = matches!(last.kind, Kind::If | Kind::Match) || crate::ast::is_value(last);
        let mut values = Vec::new();
        if !self.flow.stopped {
            if ends {
                self.ends_block = self.types.has_destructors() && last.kind == Kind::Match;
                values = self.value_of(last, ty)?;
            } else {
                self.stmt(last)?;
            }
        }
        if self.flow.stopped {
            values = vec![Expr::Const(0); self.layouts.width(ty)?];
        }
        self.leave_with(mark, &mut values)?;
        self.frames.pop();
        Ok(values)
    }

    /// A branch of an `if` or an arm of a `match`: a block, or another `if`.
    pub(super) fn branch(&mut self, b: &'a Node, want: Option<&Want>) -> R<()> {
        let Some(want) = want else {
            return if b.kind == Kind::If {
                self.stmt(b)
            } else {
                self.block(b)
            };
        };
        let values = if b.kind == Kind::If {
            self.value_of(b, want.ty)?
        } else {
            self.block_value(b, want.ty)?
        };
        if self.flow.stopped {
            return Ok(());
        }
        let locals = want.locals.iter().map(|l| Expr::Get(*l)).collect();
        self.write(Place::Words(locals), values)
    }

    /// The value of an `if`, a `match` or a `loop`.
    pub(super) fn chosen(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        let ty = match is_of_parts(n) {
            // The word of the part, and what is to be freed.
            true => Ty::tuple(&[Ty::I64; 2]).unwrap_or(Ty::I64),
            false => self.ty(n)?,
        };
        let want = Want {
            ty,
            locals: {
                let width = self.layouts.width(ty)?;
                self.word_locals(width)
            },
        };
        match n.kind {
            Kind::If => self.if_(n, Some(&want))?,
            Kind::Match => self.match_(n, Some(&want))?,
            _ => {
                let locals = want.locals.clone();
                self.loop_value(n, want)?;
                return Ok(locals.into_iter().map(Expr::Get).collect());
            }
        }
        Ok(want.locals.into_iter().map(Expr::Get).collect())
    }

    pub(super) fn stmt(&mut self, s: &'a Node) -> R<()> {
        match s.kind {
            Kind::Let | Kind::LetMut | Kind::LetTuple => return self.let_(s),
            Kind::If => return self.if_(s, None),
            Kind::Match => return self.match_(s, None),
            Kind::While => return self.while_(s),
            Kind::ForRange | Kind::ForThrough => return self.for_range(s),
            Kind::ForEach => return self.for_each(s),
            Kind::Break | Kind::Continue => return self.jump(s),
            Kind::Labeled => {
                self.label = &s.val;
                return self.stmt(&s.kids[0]);
            }
            Kind::Return => return self.return_(s),
            _ => {}
        }
        let mark = self.vars.len();
        match s.kind {
            Kind::Assign => self.assign(s)?,
            Kind::AssignIndex => self.assign_place(s)?,
            Kind::AssignTuple => self.assign_tuple(s)?,
            Kind::ExprStmt => self.run(&s.kids[0])?,
            _ => self.run(s)?,
        }
        self.leave(mark)
    }

    /// Evaluates an expression for what it does.
    fn run(&mut self, e: &'a Node) -> R<()> {
        let spot = self.spot(e)?;
        if let (None, false) = (spot.owner, self.flow.stopped) {
            let width = self.layouts.width(spot.ty)?;
            let values = match spot.place {
                Place::Words(words) => words,
                Place::Memory { base, .. } if width == 0 => vec![base],
                place => place.words(width.min(1)),
            };
            self.discard(values);
        }
        Ok(())
    }

    fn let_(&mut self, s: &'a Node) -> R<()> {
        self.names_line = self.line(s);
        let mark = self.vars.len();
        let init = &s.kids[1];
        if s.val == "_" {
            self.run(init)?;
            return self.leave(mark);
        }
        let ty = self.ty(s)?;
        if check::chained(ty).is_some() {
            return self.let_chain(&s.val, init, ty);
        }
        if init.kind == Kind::Ref && check::is_lent_part(&init.kids[0]) {
            let (at, kept) = self.part_of_list(&init.kids[0])?;
            self.leave(mark)?;
            self.declare_part(&at, kept);
            let place = Place::Words(vec![at]);
            self.vars.push(Var::plain(&s.val, ty, place));
            return Ok(());
        }
        if is_of_parts(s) {
            return self.let_part(s, ty);
        }
        if init.kind == Kind::Ref || s.kind == Kind::LetTuple && matches!(ty, Ty::Ref(..)) {
            let mut spot = self.spot(init)?;
            let to = ty.target();
            if matches!(to, Ty::Dyn(..)) && spot.ty != to {
                spot = Spot {
                    place: self.object_lent(spot.place, spot.ty, to)?,
                    ty: to,
                    owner: None,
                    held: false,
                };
            }
            if !matches!(ty, Ty::Ref(..) | Ty::Slice(..)) {
                let mut values = self.read(spot.place, ty)?;
                self.leave_with(mark, &mut values)?;
                return self.declare_all(&s.val, ty, values);
            }
            if s.kind == Kind::LetMut {
                let place = self.steady_place(spot.place);
                let word = self.word_of(place, ty)?;
                let at = self.word_local();
                self.set(at, word);
                self.leave(mark)?;
                return self.declare_cursor(&s.val, ty, at);
            }
            let place = self.steady_place(spot.place);
            self.leave(mark)?;
            if s.kind == Kind::LetTuple {
                return self.declare_seen(&s.val, ty, place, Self::name_place);
            }
            self.vars.push(Var::plain(&s.val, spot.ty, place));
            return Ok(());
        }
        if let Ty::Arr(elem, len) = ty {
            return self.array(&s.val, init, *elem, len);
        }
        if s.kind == Kind::Let && init.kind == Kind::Str {
            // A literal owns nothing, and this one stays what it is.
            let place = Place::Words(vec![Expr::Text(init.val.clone())]);
            self.vars.push(Var::plain(&s.val, ty, place));
            return Ok(());
        }
        if s.kind == Kind::LetTuple && init.kind == Kind::Var {
            // What gets no name stays in the variable it is in.
            let whole = self.variable(&init.val)?;
            let stays = |w: &Spot| w.owner.is_some() && w.ty == ty && self.types.shows_end(ty);
            if let Some(spot) = whole.filter(stays) {
                return self.let_named(&s.val, spot);
            }
        }
        let mut values = self.value_of(init, ty)?;
        self.leave_with(mark, &mut values)?;
        let var = self.vars.len();
        if let (Ty::Ref(..), Kind::LetMut) = (ty, s.kind) {
            let at = self.word_local();
            self.set(at, values.remove(0));
            return self.declare_cursor(&s.val, ty, at);
        }
        self.declare_all(&s.val, ty, values)?;
        if crate::ast::is_unset(init) {
            self.moved(var, 0, self.layouts.width(ty)?);
            self.vars[var..].iter_mut().for_each(|v| v.is_unset = true);
        }
        Ok(())
    }

    /// `let mut rest = &list;` where `rest = &rest[1..];` comes later.
    fn let_part(&mut self, s: &'a Node, ty: Ty) -> R<()> {
        let mark = self.vars.len();
        let alike = self.look_alike(ty.target())?;
        let (word, own) = self.part_looked_at(&s.kids[1], alike)?;
        self.leave(mark)?;
        let [at, part] = [word, own].map(|value| {
            let local = self.word_local();
            self.set(local, value);
            local
        });
        self.vars.push(Var {
            owners: vec![0],
            ..Var::plain("", alike, Place::Words(vec![Expr::Get(part)]))
        });
        self.declare_cursor(&s.val, ty, at)?;
        if let Some(var) = self.vars.last_mut() {
            var.part = Some((part, alike));
        }
        Ok(())
    }

    /// The type of a list whose elements are as large as those of `ty` and own nothing.
    fn look_alike(&self, ty: Ty) -> R<Ty> {
        fn words(count: usize) -> Option<Ty> {
            match count {
                0 | 1 => Some(Ty::I64),
                _ => Ty::tuple(&[words(count / 2)?, words(count - count / 2)?]),
            }
        }
        let Some(elem) = ty.element().filter(|_| ty != Ty::String) else {
            return Ok(ty);
        };
        if !self.layouts.is_owned(elem) {
            return Ok(ty);
        }
        match words(self.layouts.stride(elem)?) {
            Some(alike) => Ok(Ty::Vec(alike.leak())),
            None => internal("no type of this size"),
        }
    }

    /// What a way through an `if` or a `match` ends in that gives a variable its part: the word
    /// and what is to be freed.
    pub(super) fn part_by_way(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        if matches!(n.kind, Kind::If | Kind::Match) {
            return self.chosen(n);
        }
        let alike = self.look_alike(self.ty(n)?.target())?;
        let (word, own) = self.part_looked_at(n, alike)?;
        Ok(vec![word, own])
    }

    /// The word of `&list`, `&list[1..]` or the same for a text, and what is to be freed when
    /// nobody looks at it any more, or zero. What is in the part is still that of the list.
    fn part_looked_at(&mut self, n: &'a Node, alike: Ty) -> R<(Expr, Expr)> {
        if matches!(n.kind, Kind::If | Kind::Match) {
            let mut words = self.chosen(n)?.into_iter();
            return match (words.next(), words.next()) {
                (Some(word), Some(own)) => Ok((word, own)),
                _ => internal("a part of a list without its words"),
            };
        }
        let of = &n.kids[0];
        let mark = self.vars.len();
        let is_part = of.kind == Kind::Index && of.kids[1].kind == Kind::Range;
        let elem = alike.element().filter(|_| alike != Ty::String);
        let word = if crate::ast::is_empty_part(n) {
            let list = self.value_of(of, self.ty(of)?)?;
            list.into_iter().next().unwrap_or(Expr::Const(0))
        } else if is_part {
            let (_, mut words) = self.ends_of(of)?;
            words.extend(self.blame(of));
            match elem {
                Some(e) => self.library("std::vec::slice", Ty::leak_all(&[e]), words),
                None => self.runtime("std::string::slice", words),
            }
        } else {
            let spot = self.spot(of)?;
            let word = self.borrowed(spot.place, spot.ty)?;
            // The part that another variable stands for now is gone when that gets another one.
            let is_of_part = super::flow::root(of)
                .and_then(|name| self.find(name))
                .is_some_and(|var| self.vars[var].part.is_some());
            if !is_of_part {
                let word = self.steady(word);
                self.leave(mark)?;
                return Ok((word, Expr::Const(0)));
            }
            match elem {
                Some(e) => {
                    let step = Expr::Const(8 * self.layouts.stride(e)? as i64);
                    self.runtime("__copy_list", vec![word, step])
                }
                None => self.runtime("__clone_text", vec![word]),
            }
        };
        let word = self.steady(word);
        self.leave(mark)?;
        Ok((word.clone(), word))
    }

    /// A variable that stands for the place whose word is in the local, and later for others.
    fn declare_cursor(&mut self, name: &'a str, ty: Ty, at: Local) -> R<()> {
        let place = self.place_of(Expr::Get(at), ty)?;
        self.vars.push(Var {
            cursor: Some((at, ty)),
            ..Var::plain(name, ty.target(), place)
        });
        Ok(())
    }

    // ---- assignment -------------------------------------------------------

    /// `name = value;`, where the name may be a path of fields.
    fn assign(&mut self, s: &'a Node) -> R<()> {
        if check::assigns_itself(&s.kids[0]) {
            return self.run(&s.kids[0]);
        }
        if let (Kind::Binary, Some(own)) = (s.kids[0].kind, s.kids[0].kids.first()) {
            let is_own = own.kind == Kind::Var && own.val == s.val;
            if is_own && self.calculated_in_place(&s.kids[0])? {
                return Ok(());
            }
        }
        let ty = self.ty(s)?;
        if let (Ty::Ref(..), Some(var)) = (ty, self.find(&s.val)) {
            if let (Some((at, _)), Some((part, alike))) =
                (self.vars[var].cursor, self.vars[var].part)
            {
                let (word, own) = self.part_looked_at(&s.kids[0], alike)?;
                self.drop_value(&Place::Words(vec![Expr::Get(part)]), alike)?;
                self.set(at, word);
                self.set(part, own);
                return Ok(());
            }
            if let Some((at, _)) = self.vars[var].cursor {
                let address = self.value_of(&s.kids[0], ty)?.remove(0);
                self.set(at, address);
                return Ok(());
            }
        }
        if ty == Ty::String {
            if let Some(parts) = added(s) {
                return self.add_to(s, &parts);
            }
        }
        // `x += f()`: only what does something can change `x` on the way.
        if let (Kind::Binary, [own, more]) = (s.kids[0].kind, s.kids[0].kids.as_slice()) {
            let is_own = own.kind == Kind::Var && own.val == s.val;
            let is_plain = self.target(&s.kids[0]).is_none() && self.ty(own)? == ty;
            if is_own && is_plain && is_number(ty) && acts(more) && is_arithmetic(&s.kids[0].val) {
                return self.add_number(&s.kids[0].val, own, more, ty, s);
            }
        }
        let values = self.value_of(&s.kids[0], ty)?;
        self.store_name(&s.val, ty, values)
    }

    /// Gives a variable, or a field of one, a new value.
    fn store_name(&mut self, path: &str, ty: Ty, mut values: Vec<Expr>) -> R<()> {
        let Some(target) = self.variable(path)? else {
            return internal(format!("no variable `{path}`"));
        };
        // Another handle, or a value behind the one that is there.
        let target = match target.ty.behind().is_some() {
            true => {
                let there = self.through(target, ty);
                if let Ty::Dyn(..) = ty {
                    self.stays_the_same(&there.place, &mut values)?;
                }
                there
            }
            false => target,
        };
        let width = self.layouts.width(ty)?;
        let place = match target.owner {
            Some((var, at)) => {
                let place = target.place;
                self.after(&mut values, |s| s.free_part(var, at, &place, ty))?;
                self.renewed(var, at, width);
                place
            }
            None => self.replaced(target.place, ty, &mut values)?,
        };
        self.write(place, values)
    }

    /// Ends the program where another value would take the place of one in a lock that somebody
    /// else knows by its own type.
    fn stays_the_same(&mut self, place: &Place, values: &mut [Expr]) -> R<()> {
        let Place::Memory { base, .. } = place else {
            return Ok(());
        };
        let mut words = vec![base.clone()];
        words.extend(self.blame_line(self.names_line));
        self.after(values, |s| {
            let check = s.runtime("__stays", words);
            s.out.push(Stmt::Do(check));
            Ok(())
        })
    }

    /// Frees what is in a place that belongs to no variable, before `values` go
    /// there.
    fn replaced(&mut self, place: Place, ty: Ty, values: &mut [Expr]) -> R<Place> {
        if !self.layouts.is_owned(ty) {
            return Ok(place);
        }
        self.after(values, |s| {
            let place = s.steady_place(place);
            s.drop_value(&place, ty)?;
            Ok(place)
        })
    }

    /// `s = s + a + b;` adds to the string where it is.
    fn add_to(&mut self, s: &'a Node, parts: &[&'a Node]) -> R<()> {
        let mut texts = Vec::with_capacity(parts.len());
        for p in parts {
            let more = self.after(&mut texts, |s| s.added(p))?;
            texts.push(more);
        }
        let Some(target) = self.variable(&s.val)? else {
            return internal(format!("no variable `{}`", s.val));
        };
        if texts.len() > 1 {
            self.hold_all(&mut texts);
        }
        let place = self.steady_place(target.place);
        let mut sum = place.word(0);
        for t in texts {
            sum = self.runtime("__add", vec![sum, t]);
        }
        self.write(place, vec![sum])
    }

    /// `place[index] = value;`, `value.field = value;` and `place op= value;`
    fn assign_place(&mut self, s: &'a Node) -> R<()> {
        let [target, value] = s.kids.as_slice() else {
            return internal("an assignment without two sides");
        };
        if check::assigns_itself(s) {
            return self.run(s);
        }
        if !s.val.is_empty() && !self.generics.is_empty() {
            if self.calculated_in_place(s)? {
                return Ok(());
            }
            if let Some(values) = self.calculated(s)? {
                let ty = self.ty(target)?.target();
                return self.store_place(target, ty, values);
            }
        }
        // A call can give the place.
        let ty = self.ty(target)?.target();
        if !s.val.is_empty() && is_number(ty) {
            return self.add_number(&s.val, target, value, ty, s);
        }
        if !s.val.is_empty() {
            // The place comes first, as in `x = x + value`. Nothing in the value changes
            // what it is part of.
            let spot = self.spot(target)?;
            let place = self.steady_place(spot.place);
            if ty == BIG {
                let value = self.lend_big(value)?;
                let mut new = [self.big_operation(&s.val, place.word(0), value, s)?];
                let place = self.replaced(place, ty, &mut new)?;
                return self.write(place, new.to_vec());
            }
            let value = match ty {
                Ty::String => self.added(value)?,
                _ => self.lend(value, ty)?,
            };
            let old = place.word(0);
            let new = match ty {
                Ty::String => self.runtime("__add", vec![old, value]),
                _ => self.operation(&s.val, ty, old, value, self.line(s))?,
            };
            return self.write(place, vec![new]);
        }
        let values = self.value_of(value, ty)?;
        self.store_place(target, ty, values)
    }

    /// `place op= value` for a number. The value is worked out first and the place is looked up
    /// after that, as in Rust: what the value does to the place counts.
    fn add_number(
        &mut self,
        op: &str,
        target: &'a Node,
        value: &'a Node,
        ty: Ty,
        s: &'a Node,
    ) -> R<()> {
        let other = self.ty(value)?;
        let is_wide = ty.is_wide() || other.is_wide();
        let mut given = match is_wide {
            true => self.value_of(value, other)?,
            false => vec![self.lend(value, ty)?],
        };
        self.hold_all(&mut given);
        let spot = self.after(&mut given, |s| s.spot(target))?;
        let place = self.steady_place(spot.place);
        if is_wide {
            let old = place.words(self.layouts.width(ty)?);
            let new = self.wide_operation(op, (ty, old), (other, given), s)?;
            return self.write(place, new);
        }
        let kind = match other {
            other if other.is_whole() && !matches!(op, "<<" | ">>") => ty.with_whole(other),
            _ => ty,
        };
        let new = self.operation(op, kind, place.word(0), given.remove(0), self.line(s))?;
        self.write(place, vec![new])
    }

    /// Gives an element or a field of anything a new value.
    fn store_place(&mut self, target: &'a Node, ty: Ty, mut values: Vec<Expr>) -> R<()> {
        let mut guards = Vec::new();
        if can_leave(target) {
            self.guard(&mut values, ty, &mut guards)?;
        }
        let into_map = target.kind == Kind::Index
            && matches!(self.ty(&target.kids[0])?, Ty::Named("map" | "BTreeMap", _));
        let place = self.after(&mut values, |s| {
            if into_map {
                let base = s.spot(&target.kids[0])?;
                return Ok(Place::at(s.map_slot(target, base)?));
            }
            Ok(s.spot(target)?.place)
        })?;
        self.release(&guards)?;
        if matches!((ty, &target.kind), (Ty::Dyn(..), Kind::Unary | Kind::Call)) {
            self.stays_the_same(&place, &mut values)?;
        }
        let place = self.replaced(place, ty, &mut values)?;
        self.write(place, values)
    }

    /// `(a, v[i]) = value;`
    fn assign_tuple(&mut self, s: &'a Node) -> R<()> {
        let Some((value, targets)) = s.kids.split_last() else {
            return internal("an assignment without a value");
        };
        let ty = self.ty(s)?;
        let mut values = self.value_of(value, ty)?;
        if self.flow.stopped {
            return Ok(());
        }
        if let Some(words) = self.plain_words(targets)? {
            return self.write(Place::Words(words), values);
        }
        if !self.layouts.is_owned(ty) {
            // Storing the first may change what the others are made of.
            for v in values.iter_mut().filter(|v| !matches!(v, Expr::Const(_))) {
                self.hold(v);
            }
        }
        let whole = self.kept(values, ty)?;
        let shape = self.layouts.shape(ty)?;
        for (target, member) in targets.iter().zip(&shape.members) {
            let part = &member[0];
            let place = self.part(&whole.place, part);
            let own = self.take(whole.part(place, part, self.types))?;
            match target.kind {
                Kind::Var => self.store_name(&target.val, part.ty, own)?,
                _ => self.store_place(target, part.ty, own)?,
            }
        }
        Ok(())
    }

    /// The words of the variables, when all of them are kept in locals and own nothing.
    fn plain_words(&mut self, targets: &[Node]) -> R<Option<Vec<Expr>>> {
        let mut words = Vec::new();
        for t in targets.iter() {
            // What is no variable has no name, and neither have values made on the way.
            if t.kind != Kind::Var || t.val.contains('.') {
                return Ok(None);
            }
            let Some(spot) = self.variable(&t.val)? else {
                return Ok(None);
            };
            match spot.place {
                Place::Words(own) if !self.layouts.is_owned(spot.ty) => words.extend(own),
                _ => return Ok(None),
            }
        }
        Ok(Some(words))
    }

    // ---- leaving the function ---------------------------------------------

    fn return_(&mut self, s: &'a Node) -> R<()> {
        let mut values = Vec::new();
        if let Some(e) = s.kids.first() {
            if !is_place(e) && self.return_own_call(e)? {
                return Ok(());
            }
            values = self.value_of(e, self.ret)?;
        }
        if self.flow.stopped {
            return Ok(());
        }
        self.after(&mut values, |s| s.free_down_to(0))?;
        self.give(values)?;
        self.flow.stopped = true;
        Ok(())
    }

    /// Returns the words of the result.
    pub(super) fn give(&mut self, mut values: Vec<Expr>) -> R<()> {
        if let Some(at) = self.ret_at {
            self.write(Place::at(Expr::Get(at)), values)?;
            self.out.push(Stmt::Return(None));
            return Ok(());
        }
        // The code generator jumps back to the start for a call of the function
        // itself, which must not find an address of this round.
        if let [Expr::Call(_, args)] = values.as_slice() {
            if args.iter().any(|a| self.in_frame(a)) {
                self.hold(&mut values[0]);
            }
        }
        self.out.push(Stmt::Return(values.pop()));
        Ok(())
    }
}
