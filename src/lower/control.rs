//! `if`, `&&` and `||`, `?` and loops.

use super::doors::Hidden;
use super::exprs::Spot;
use super::flow::Var;
use super::stmts::Want;
use super::values::Place;
use super::{add, internal, Lowerer, R};
use crate::ast::{Kind, Node};
use crate::check::{APART, TAKEN};
use crate::ir::{Bin, Callee, Expr, Local, Stmt};
use crate::names;
use crate::types::{Ty, U64};

/// The rounds of a loop over neighbouring values in memory.
struct Walk {
    /// Holds the address of the value of this round.
    at: Local,
    /// The first address after the last value.
    end: Expr,
    step: i64,
}

impl Walk {
    fn cond(&self) -> Expr {
        Expr::bin(Bin::Ne, Expr::Get(self.at), self.end.clone())
    }

    fn next(&self) -> Stmt {
        Stmt::Set(self.at, add(Expr::Get(self.at), self.step))
    }
}

/// What a loop over a map names in every round.
struct Entry<'a> {
    names: names::OfEntry<'a>,
    key: Ty,
    /// The type of the value, or of the whole entry if it has one name.
    value: Ty,
    /// Counts the entries, if somebody asks.
    position: Option<Local>,
}

impl Entry<'_> {
    fn value_type(&self) -> Ty {
        match (self.names.key, self.value.target().tuple_parts()) {
            (None, Some([_, value])) => *value,
            _ => self.value,
        }
    }

    fn count(&self) -> Option<Stmt> {
        self.position.map(|i| Stmt::Set(i, add(Expr::Get(i), 1)))
    }
}

fn is_written(stmts: &[Stmt], local: Local) -> bool {
    stmts.iter().any(|s| match s {
        Stmt::Set(l, _) => *l == local,
        Stmt::If(_, a, b) => is_written(a, local) || is_written(b, local),
        Stmt::Loop { body, next, .. } => is_written(body, local) || is_written(next, local),
        _ => false,
    })
}

impl<'a> Lowerer<'a> {
    // ---- conditions -------------------------------------------------------

    /// A condition, with what was made for it freed again.
    pub(super) fn condition(&mut self, n: &'a Node) -> R<Expr> {
        let mark = self.vars.len();
        let mut cond = [self.word(n)?];
        self.leave_with(mark, &mut cond)?;
        let [cond] = cond;
        Ok(cond)
    }

    pub(super) fn if_(&mut self, n: &'a Node, want: Option<&Want>) -> R<()> {
        let cond = self.condition(&n.kids[0])?;
        if let Expr::Const(c) = cond {
            // Known in a function with type parameters, for these types, and in one that asks
            // whether there are threads. Nothing the other branch needs has to be there.
            return match (c != 0, n.kids.get(2)) {
                (true, _) => self.branch(&n.kids[1], want),
                (false, Some(b)) => self.branch(b, want),
                (false, None) => Ok(()),
            };
        }
        let yes = self.way(|s| s.branch(&n.kids[1], want))?;
        let no = match n.kids.get(2) {
            Some(b) => self.way(|s| s.branch(b, want))?,
            None => (Vec::new(), self.flow.clone()),
        };
        let mut ways = [yes, no];
        self.meet(&mut ways)?;
        let [(yes, _), (no, _)] = ways;
        self.out.push(Stmt::If(cond, yes, no));
        Ok(())
    }

    /// `a && b` and `a || b`: the right side is evaluated only if it matters.
    pub(super) fn logic(&mut self, n: &'a Node) -> R<Expr> {
        let all = n.val == "&&";
        // What is made for a side goes away with it, which can show.
        let left = match self.types.has_destructors() {
            true => self.condition(&n.kids[0])?,
            false => self.word(&n.kids[0])?,
        };
        if let Expr::Const(c) = left {
            // Known beforehand, as whether there are threads, so that only one side is needed.
            return match (c != 0) == all {
                true => self.condition(&n.kids[1]),
                false => Ok(left),
            };
        }
        let mut right = Expr::Const(0);
        let result = self.word_local();
        let (mut stmts, flow) = self.way(|s| {
            right = s.condition(&n.kids[1])?;
            Ok(())
        })?;
        if stmts.is_empty() && flow == self.flow {
            let (left, right) = (Box::new(left), Box::new(right));
            return Ok(if all {
                Expr::All(left, right)
            } else {
                Expr::Any(left, right)
            });
        }
        if !flow.stopped {
            stmts.push(Stmt::Set(result, right));
        }
        let mut ways = [(stmts, flow), (Vec::new(), self.flow.clone())];
        self.meet(&mut ways)?;
        let [(then, _), (other, _)] = ways;
        self.set(result, left);
        self.out.push(if all {
            Stmt::If(Expr::Get(result), then, other)
        } else {
            Stmt::If(Expr::Get(result), other, then)
        });
        Ok(Expr::Get(result))
    }

    /// `value?`
    pub(super) fn propagate(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        let from = self.ty(&n.kids[0])?;
        if let (Ty::Ref(..), Ty::Ref(..)) = (from, self.ty(n)?) {
            return self.propagate_place(n);
        }
        let mut values = self.value_of(&n.kids[0], from)?;
        self.hold_all(&mut values);
        // `none` comes before `some`, and `ok` before `err`.
        let is_option = matches!(from, Ty::Named("option", _));
        let (good, bad) = if is_option { (1, 0) } else { (0, 1) };
        let ret = self.ret;
        let failed = Expr::bin(Bin::Eq, values[0].clone(), Expr::Const(bad as i64));
        let source = self.layouts.shape(from)?;
        let (stmts, _) = self.way(|s| {
            let target = s.layouts.shape(ret)?;
            let mut words = vec![Expr::Const(0); target.width];
            words[0] = Expr::Const(bad as i64);
            for (a, b) in source.members[bad].iter().zip(&target.members[bad]) {
                let mut error = values[a.at..a.at + a.width].to_vec();
                if let Some((function, types)) = s.target(n) {
                    error = s.converted(function, types, a.ty, error)?;
                }
                for (k, word) in error.into_iter().enumerate() {
                    words[b.at + k] = word;
                }
            }
            s.after(&mut words, |s| s.free_down_to(0))?;
            s.give(words)?;
            s.flow.stopped = true;
            Ok(())
        })?;
        self.out.push(Stmt::If(failed, stmts, Vec::new()));
        Ok(match source.members[good].first() {
            Some(p) => values[p.at..p.at + p.width].to_vec(),
            None => Vec::new(),
        })
    }

    /// `place?` for an `option` that stays where it is: the place of what is in there.
    fn propagate_place(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        let spot = self.spot(&n.kids[0])?;
        let place = self.steady_place(spot.place);
        let failed = Expr::bin(Bin::Eq, place.word(0), Expr::Const(0));
        let (stmts, _) = self.way(|s| {
            // `none`, whatever the function returns otherwise.
            let mut words = vec![Expr::Const(0); s.layouts.width(s.ret)?];
            s.after(&mut words, |s| s.free_down_to(0))?;
            s.give(words)?;
            s.flow.stopped = true;
            Ok(())
        })?;
        self.out.push(Stmt::If(failed, stmts, Vec::new()));
        let shape = self.layouts.shape(spot.ty)?;
        let part = shape.members[1][0];
        let place = self.part(&place, &part);
        let ty = self.ty(n)?;
        Ok(vec![self.word_of(place, ty)?])
    }

    /// What a function makes of an error.
    fn converted(
        &mut self,
        function: &'static str,
        types: &'static [Ty],
        ty: Ty,
        error: Vec<Expr>,
    ) -> R<Vec<Expr>> {
        let Some(sig) = self.sigs.function(function) else {
            return internal(format!("no signature of `{function}`"));
        };
        let ret = self.types.filled(sig.ret, &sig.generics, types);
        let is_lent = matches!(sig.params[0], Ty::Ref(..));
        let callee = Callee::Fn(self.symbol_of(function, types));
        if !is_lent {
            return self.result_of(callee, error, ret);
        }
        let mark = self.vars.len();
        let place = self.kept(error, ty)?.place;
        let word = self.borrowed(place, ty)?;
        let mut made = self.result_of(callee, vec![word], ret)?;
        self.leave_with(mark, &mut made)?;
        Ok(made)
    }

    // ---- loops ------------------------------------------------------------

    /// What the loop that has just begun needs besides the variables of the program.
    fn hide(&mut self, kind: &str, words: Vec<Expr>, types: Vec<Ty>) {
        if let Some(l) = self.loops.last_mut() {
            l.hidden = Hidden {
                kind: kind.to_string(),
                words,
                types,
                stays: false,
            };
        }
    }

    /// The loop is over, by its condition if it `ends`.
    fn end_loop(&mut self, cond: Expr, body: Vec<Stmt>, mut next: Vec<Stmt>, ends: bool) {
        next.extend(self.door());
        self.out.push(Stmt::Loop { cond, body, next });
        self.leave_loop(ends);
    }

    pub(super) fn while_(&mut self, s: &'a Node) -> R<()> {
        self.enter_loop(&s.kids, None)?;
        let mut cond = [Expr::Const(0)];
        let mut body = self.aside(|l| {
            cond = [l.condition(&s.kids[0])?];
            // What the condition took away is not there for the next round.
            l.after(&mut cond, Lowerer::end_round)
        })?;
        let [cond] = cond;
        let forever = matches!(cond, Expr::Const(c) if c != 0);
        let simple = body.is_empty();
        if !simple && !forever {
            body.push(Stmt::If(
                cond.clone().negated(),
                vec![Stmt::Break(0)],
                Vec::new(),
            ));
        }
        let flow = self.flow.clone();
        body.extend(self.aside(|l| l.round(&s.kids[1]))?);
        self.flow = flow;
        let cond = if simple { cond } else { Expr::Const(1) };
        self.end_loop(cond, body, Vec::new(), !forever);
        Ok(())
    }

    /// A `loop` that a `break` gives a value.
    pub(super) fn loop_value(&mut self, n: &'a Node, want: Want) -> R<()> {
        self.label = &n.val;
        self.enter_loop(&n.kids, Some(want))?;
        let flow = self.flow.clone();
        let body = self.aside(|l| l.round(&n.kids[0]))?;
        self.flow = flow;
        self.end_loop(Expr::Const(1), body, Vec::new(), false);
        Ok(())
    }

    /// The body of a loop.
    fn round(&mut self, body: &'a Node) -> R<()> {
        self.block(body)?;
        if !self.flow.stopped {
            self.end_round()?;
        }
        Ok(())
    }

    /// The same for numbers of 128 bits.
    fn for_wide_range(&mut self, s: &'a Node, ty: Ty) -> R<()> {
        let mark = self.vars.len();
        let mut ends = self.value_of(&s.kids[0], ty)?;
        let to = self.after(&mut ends, |l| l.value_of(&s.kids[1], ty))?;
        ends.extend(to);
        self.leave_with(mark, &mut ends)?;
        // The body may change what the end was read from.
        ends.iter_mut().for_each(|word| self.hold(word));
        let [ih, il, th, tl] = ends.as_slice() else {
            return super::internal("a range of 128 bits in other than four words");
        };
        let (i, to) = ([ih, il].map(Expr::clone), [th, tl].map(Expr::clone));
        let (cond, next) = self.wide_steps(ty, &i, to, s.kind == Kind::ForThrough)?;
        self.enter_loop(&s.kids[2..], None)?;
        ends.push(cond.clone());
        self.hide(s.kind.name(), ends, vec![ty]);
        let body = self.aside(|l| {
            let mark = l.vars.len();
            l.vars
                .push(Var::plain(&s.val, ty, Place::Words(i.to_vec())));
            l.round(&s.kids[2])?;
            l.vars.truncate(mark);
            Ok(())
        })?;
        self.end_loop(cond, body, next, true);
        Ok(())
    }

    pub(super) fn for_range(&mut self, s: &'a Node) -> R<()> {
        let ty = self.ty(&s.kids[0])?;
        if ty.is_wide() {
            return self.for_wide_range(s, ty);
        }
        let mark = self.vars.len();
        let mut ends = [self.word(&s.kids[0])?, Expr::Const(0)];
        let to = self.after(&mut ends[..1], |l| l.word(&s.kids[1]))?;
        ends[1] = to;
        // What was made for the ends stays until the loop is over, if that shows.
        let stays = self.vars[mark..].iter().any(|v| self.types.shows_end(v.ty));
        if !stays {
            self.leave_with(mark, &mut ends)?;
        }
        let [from, mut to] = ends;
        // The upper half of the numbers without a sign looks negative. Up to one of them from a
        // small one a loop never ends, for all that anybody can see.
        let is_large = ty == U64 || self.ty(&s.kids[1])? == U64;
        let is_small = matches!(from, Expr::Const(from) if (0..1 << 62).contains(&from));
        match to {
            Expr::Const(end) if is_large && is_small && end < 0 => to = Expr::Const(i64::MAX),
            Expr::Const(_) => {}
            _ if is_large && is_small => {
                let end = self.word_local();
                self.set(end, to);
                let is_far = Expr::bin(Bin::Lt, Expr::Get(end), Expr::Const(0));
                let most = vec![Stmt::Set(end, Expr::Const(i64::MAX))];
                self.out.push(Stmt::If(is_far, most, Vec::new()));
                to = Expr::Get(end);
            }
            _ => {}
        }
        let (less, at_most) = match is_large && !is_small {
            true => (Bin::Ult, Bin::Ule),
            false => (Bin::Lt, Bin::Le),
        };
        let around_none = |from: &Expr, to: &Expr| {
            let after = matches!(from, Expr::Const(from) if *from >= 0xD800);
            after || matches!(to, Expr::Const(to) if *to < 0xD800)
        };
        let skips = ty == Ty::Char && !around_none(&from, &to);
        let i = self.word_local();
        self.set(i, from);
        let mut more = None;
        if self.is_hot {
            // Before the body, whose loops have to hand it on too.
            if !matches!(to, Expr::Const(_)) {
                self.hold(&mut to);
                more = (s.kind != Kind::ForRange).then(|| self.word_local());
            }
        }
        self.enter_loop(&s.kids[2..], None)?;
        let mut hidden = vec![Expr::Get(i), to.clone()];
        hidden.extend(more.map(Expr::Get));
        self.hide(s.kind.name(), hidden, Vec::new());
        let body = self.aside(|l| {
            let mark = l.vars.len();
            let place = Place::Words(vec![Expr::Get(i)]);
            l.vars.push(Var::plain(&s.val, Ty::I64, place));
            l.round(&s.kids[2])?;
            l.vars.truncate(mark);
            Ok(())
        })?;
        let to = match to {
            Expr::Const(_) => to,
            Expr::Get(l) if !is_written(&body, l) => to,
            mut to => {
                self.hold(&mut to);
                to
            }
        };
        let mut next = vec![Stmt::Set(i, add(Expr::Get(i), 1))];
        if skips {
            // The numbers from D800 to DFFF are no characters.
            let is_none = Expr::bin(Bin::Eq, Expr::Get(i), Expr::Const(0xD800));
            let after = vec![Stmt::Set(i, Expr::Const(0xE000))];
            next.push(Stmt::If(is_none, after, Vec::new()));
        }
        let cond = match (s.kind, to) {
            (Kind::ForRange, to) => Expr::bin(less, Expr::Get(i), to),
            (_, Expr::Const(to)) if to < i64::MAX && less == Bin::Lt => {
                Expr::bin(Bin::Lt, Expr::Get(i), Expr::Const(to + 1))
            }
            // One past the end may be no number any more.
            (_, to) => {
                let more = more.unwrap_or_else(|| self.word_local());
                self.set(more, Expr::bin(at_most, Expr::Get(i), to.clone()));
                let goes_on = Expr::bin(less, Expr::Get(i), to);
                next.insert(0, Stmt::Set(more, goes_on));
                Expr::Get(more)
            }
        };
        self.end_loop(cond, body, next, true);
        self.leave(mark)
    }

    /// The values that follow the length word at `list`, `step` bytes apart.
    fn walk(&mut self, list: Expr, step: i64) -> Walk {
        let list = self.steady(list);
        let at = self.word_local();
        let end = self.word_local();
        let bytes = Expr::bin(Bin::Mul, list.clone().len(), Expr::Const(step));
        self.set(at, add(list, 8));
        self.set(end, Expr::bin(Bin::Add, Expr::Get(at), bytes));
        Walk {
            at,
            end: Expr::Get(end),
            step,
        }
    }

    /// Runs `each` with the address of every element of a list of `elem`.
    pub(super) fn for_elements(
        &mut self,
        list: Expr,
        elem: Ty,
        each: impl FnOnce(&mut Self, Expr) -> R<()>,
    ) -> R<()> {
        let step = 8 * self.layouts.stride(elem)? as i64;
        let walk = self.walk(list, step);
        let body = self.aside(|s| each(s, Expr::Get(walk.at)))?;
        self.out.push(Stmt::Loop {
            cond: walk.cond(),
            body,
            next: vec![walk.next()],
        });
        Ok(())
    }

    /// Declares the variables of a loop for the value at an address. `noted` is what the
    /// checker declared them as.
    fn loop_var(&mut self, names: &'a str, noted: Ty, at: Expr) -> R<()> {
        self.declare_seen(names, noted, Place::at(at), Self::loop_name)
    }

    fn loop_name(&mut self, name: &'a str, noted: Ty, place: Place) -> R<()> {
        let ty = noted.target();
        let one = self.layouts.width(ty)? == 1;
        let place = match (noted, place) {
            // One word that does not change during the round is read once.
            (Ty::Ref(_, true), place) => place,
            (_, place) if one => self.steady_place(Place::Words(place.words(1))),
            (_, place) => place,
        };
        self.vars.push(Var::plain(name, ty, place));
        Ok(())
    }

    /// `for x in items { }`, `for i, x in items { }`, `for key, value in map { }`
    pub(super) fn for_each(&mut self, s: &'a Node) -> R<()> {
        let is_own = matches!(self.target(s), Some((name, _)) if name.ends_with("::into_iter"));
        // What the functions of a chain do shows between the rounds.
        if is_own || self.is_chain(&s.kids[0])? || self.is_acting(&s.kids[0]) {
            return self.for_chain(s);
        }
        if let Some((APART, [key])) = self.target(s) {
            return self.for_apart(s, *key);
        }
        self.names_line = self.line(s);
        let mark = self.vars.len();
        let (first, second) = names::of_loop(&s.val);
        let items = match s.kids[0].kind {
            Kind::Ref => &s.kids[0].kids[0],
            _ => &s.kids[0],
        };
        let noted = self.ty(s)?;
        if let Some(next) = self.line_source(items) {
            return self.for_lines(s, &items.kids[0], next, first, second);
        }
        let spot = self.spot(items)?;
        if let Ty::Named(name @ ("map" | "BTreeMap"), _) = spot.ty {
            let mut entry = Entry {
                names: names::of_entry(&s.val),
                key: self.key_type(s)?,
                value: noted,
                position: None,
            };
            if entry.names.position.is_some_and(|name| name != "_") {
                let i = self.word_local();
                self.set(i, Expr::Const(0));
                entry.position = Some(i);
            }
            match name {
                "BTreeMap" => self.for_ordered(s, spot.place, &entry)?,
                _ => self.for_entries(s, spot.place, &entry)?,
            }
            return self.leave(mark);
        }
        if spot.ty.is_range() {
            self.for_numbers(s, spot.place, first, second, noted)?;
            return self.leave(mark);
        }
        if let Ty::Named("receiver", types) = spot.ty {
            self.for_received(s, spot, types, first, second, noted)?;
            return self.leave(mark);
        }
        if let Ty::Named("deque", _) = spot.ty {
            self.for_queue(s, spot, first, second, noted)?;
            return self.leave(mark);
        }
        let is_taken = matches!(self.target(s), Some((TAKEN, _)));
        let takes = is_taken && !matches!(noted, Ty::Ref(..));
        let elem = match spot.ty {
            // Its values are the keys of a map.
            Ty::Named("set" | "BTreeSet" | "heap" | "BinaryHeap", [t]) => Some(*t),
            ty => ty.element(),
        };
        // There are no copies of these for a list of its own.
        let seen = match (spot.ty, elem) {
            (Ty::Named(kind @ ("deque" | "BTreeSet"), types), Some(e))
                if self.types.with_drop(e).is_some() =>
            {
                Some((kind, types, Ty::Ref(e.leak(), true)))
            }
            _ => None,
        };
        let elem = seen.map(|(_, _, place)| place).or(elem);
        let is_other = matches!(spot.ty, Ty::Named(..));
        let step = match elem {
            Some(e) => 8 * self.layouts.stride(e)? as i64,
            None => 1,
        };
        let is_text = elem.is_none();
        let list = if takes {
            let ty = spot.ty;
            // In a local of its own: the variable it was in may get a new value.
            let mut list = self.take(spot)?.remove(0);
            self.hold(&mut list);
            let walk = self.walk(list.clone(), step);
            // Until the loop is over, what is left of the list belongs to it.
            self.vars.push(Var {
                owners: vec![0],
                is_rest: true,
                ..Var::plain("", ty, Place::Words(vec![list, Expr::Get(walk.at)]))
            });
            walk
        } else {
            let list = match seen {
                Some((kind, types, place)) => {
                    let all = crate::types::intern(&format!("std::{kind}::all_seen"));
                    let word = self.borrowed(spot.place, spot.ty)?;
                    let list = self.library(all, types, vec![word]);
                    self.kept(vec![list], Ty::Vec(place.leak()))?.place.word(0)
                }
                None if is_other => self.as_list(spot)?,
                None => spot.place.word(0),
            };
            self.walk(list, step)
        };
        let i = match first {
            Some(name) if name != "_" => {
                let i = self.word_local();
                self.set(i, Expr::Const(0));
                Some((name, i))
            }
            _ => None,
        };
        self.enter_loop(&s.kids[1..], None)?;
        let mut hidden = vec![Expr::Get(list.at), list.end.clone()];
        hidden.extend(i.map(|(_, i)| Expr::Get(i)));
        let kind = format!("each {step} {is_text} {takes}");
        self.hide(&kind, hidden, vec![noted]);
        let body = self.aside(|l| {
            let mark = l.vars.len();
            if let Some((name, i)) = i {
                let place = Place::Words(vec![Expr::Get(i)]);
                l.vars.push(Var::plain(name, Ty::I64, place));
            }
            let at = Expr::Get(list.at);
            if takes {
                let mut values = l.read(Place::at(at), noted)?;
                l.hold_all(&mut values);
                l.out.push(list.next());
                l.declare_given(second, noted, values)?;
            } else if is_text {
                let byte = l.steady(Expr::LoadByte(Box::new(at), 0));
                let place = Place::Words(vec![byte]);
                l.vars.push(Var::plain(second, Ty::I64, place));
            } else if let Some(ty @ Ty::Ref(..)) = elem {
                // The list has places in it.
                let place = l.lent_there(ty, Place::at(at))?;
                l.declare_seen(second, noted, place, Self::loop_name)?;
            } else {
                l.loop_var(second, noted, at)?;
            }
            l.block(&s.kids[1])?;
            l.leave(mark)?;
            if !l.flow.stopped {
                l.end_round()?;
            }
            Ok(())
        })?;
        let mut next: Vec<Stmt> = Vec::new();
        if !takes {
            next.push(list.next());
        }
        if let Some((_, i)) = i {
            next.push(Stmt::Set(i, add(Expr::Get(i), 1)));
        }
        self.end_loop(list.cond(), body, next, true);
        self.leave(mark)
    }

    /// A loop over the elements of a deque where they lie: in two lists, the first of which goes
    /// the other way round.
    fn for_queue(
        &mut self,
        s: &'a Node,
        spot: Spot,
        first: Option<&'a str>,
        second: &'a str,
        noted: Ty,
    ) -> R<()> {
        let step = self.step_of(noted)?;
        let place = self.steady_place(spot.place);
        let [front, back] = [0, 1].map(|at| self.steady(place.word(at)));
        let turn = self.steady(front.clone().len());
        let mut end = Expr::bin(Bin::Add, turn.clone(), back.clone().len());
        self.hold(&mut end);
        let [i, at] = [(); 2].map(|()| self.word_local());
        self.set(i, Expr::Const(0));
        self.enter_loop(&s.kids[1..], None)?;
        let hidden = vec![
            Expr::Get(i),
            end.clone(),
            front.clone(),
            back.clone(),
            turn.clone(),
        ];
        self.hide(&format!("queue {step}"), hidden, vec![noted]);
        let body = self.aside(|l| {
            let apart = |list: Expr, count: Expr| {
                let bytes = Expr::bin(Bin::Mul, count, Expr::Const(step));
                Stmt::Set(at, Expr::bin(Bin::Add, add(list, 8), bytes))
            };
            let from_end = Expr::bin(Bin::Sub, add(turn.clone(), -1), Expr::Get(i));
            let from_start = Expr::bin(Bin::Sub, Expr::Get(i), turn.clone());
            l.out.push(Stmt::If(
                Expr::bin(Bin::Lt, Expr::Get(i), turn.clone()),
                vec![apart(front, from_end)],
                vec![apart(back, from_start)],
            ));
            let mark = l.vars.len();
            if let Some(name) = first.filter(|name| *name != "_") {
                let place = Place::Words(vec![Expr::Get(i)]);
                l.vars.push(Var::plain(name, Ty::I64, place));
            }
            l.loop_var(second, noted, Expr::Get(at))?;
            l.block(&s.kids[1])?;
            l.leave(mark)?;
            if !l.flow.stopped {
                l.end_round()?;
            }
            Ok(())
        })?;
        let next = vec![Stmt::Set(i, add(Expr::Get(i), 1))];
        let cond = Expr::bin(Bin::Lt, Expr::Get(i), end);
        self.end_loop(cond, body, next, true);
        Ok(())
    }

    /// A loop over what comes out of a channel, which waits for it in each round.
    fn for_received(
        &mut self,
        s: &'a Node,
        spot: Spot,
        types: &'static [Ty],
        first: Option<&'a str>,
        second: &'a str,
        noted: Ty,
    ) -> R<()> {
        let ty = spot.ty;
        let place = match self.target(s) {
            // It goes when the loop is over.
            Some((TAKEN, _)) => {
                let values = self.take(spot)?;
                self.kept(values, ty)?.place
            }
            _ => self.steady_place(spot.place),
        };
        let word = place.word(0);
        let i = self.word_local();
        if first.is_some() {
            self.set(i, Expr::Const(0));
        }
        self.enter_loop(&s.kids[1..], None)?;
        let body = self.aside(|l| {
            let mark = l.vars.len();
            let next = Ty::with_args("option", &[noted]);
            let callee = Callee::Fn(l.symbol_of("__next_received", types));
            let mut words = l.result_of(callee, vec![word], next)?;
            l.hold_all(&mut words);
            let is_over = Expr::bin(Bin::Eq, words[0].clone(), Expr::Const(0));
            l.out
                .push(Stmt::If(is_over, vec![Stmt::Break(0)], Vec::new()));
            if let Some(name) = first {
                let place = Place::Words(vec![Expr::Get(i)]);
                l.vars.push(Var::plain(name, Ty::I64, place));
            }
            let shape = l.layouts.shape(next)?;
            let values = match shape.members[1].first() {
                Some(p) => words[p.at..p.at + p.width].to_vec(),
                None => Vec::new(),
            };
            l.declare_given(second, noted, values)?;
            l.block(&s.kids[1])?;
            l.leave(mark)?;
            if !l.flow.stopped {
                l.end_round()?;
            }
            Ok(())
        })?;
        let mut next = Vec::new();
        if first.is_some() {
            next.push(Stmt::Set(i, add(Expr::Get(i), 1)));
        }
        self.out.push(Stmt::Loop {
            cond: Expr::Const(1),
            body,
            next,
        });
        self.leave_loop(true);
        Ok(())
    }

    /// A loop over the numbers of a range.
    fn for_numbers(
        &mut self,
        s: &'a Node,
        range: Place,
        first: Option<&'a str>,
        second: &'a str,
        noted: Ty,
    ) -> R<()> {
        let words = self.steady_place(range).words(3);
        let [x, left] = [self.word_local(), self.word_local()];
        let mut step = words[1].clone();
        if !matches!(step, Expr::Const(_)) {
            self.hold(&mut step);
        }
        self.set(x, words[0].clone());
        self.set(left, words[2].clone());
        let i = self.word_local();
        if first.is_some() {
            self.set(i, Expr::Const(0));
        }
        self.enter_loop(&s.kids[1..], None)?;
        let mut hidden = vec![Expr::Get(x), Expr::Get(left), step.clone()];
        hidden.extend(first.map(|_| Expr::Get(i)));
        self.hide("numbers", hidden, Vec::new());
        let body = self.aside(|l| {
            let mark = l.vars.len();
            for (name, local, ty) in [(first.unwrap_or("_"), i, Ty::I64), (second, x, noted)] {
                if name != "_" {
                    let place = Place::Words(vec![Expr::Get(local)]);
                    l.vars.push(Var::plain(name, ty, place));
                }
            }
            l.round(&s.kids[1])?;
            l.vars.truncate(mark);
            Ok(())
        })?;
        let mut next = vec![
            Stmt::Set(x, Expr::bin(Bin::Add, Expr::Get(x), step)),
            Stmt::Set(left, add(Expr::Get(left), -1)),
        ];
        if first.is_some() {
            next.push(Stmt::Set(i, add(Expr::Get(i), 1)));
        }
        let cond = Expr::bin(Bin::Gt, Expr::Get(left), Expr::Const(0));
        self.end_loop(cond, body, next, true);
        Ok(())
    }

    /// A loop over the entries of a map, which lie in two lists.
    fn for_entries(&mut self, s: &'a Node, map: Place, entry: &Entry<'a>) -> R<()> {
        let map = self.steady_place(map);
        let keys = {
            let step = self.step_of(entry.key)?;
            self.walk(map.word(0), step)
        };
        let values = {
            let step = self.step_of(entry.value_type())?;
            let at = self.word_local();
            self.set(at, add(map.word(1), 8));
            let end = Expr::Const(0);
            Walk { at, end, step }
        };
        self.enter_loop(&s.kids[1..], None)?;
        let mut hidden = vec![Expr::Get(keys.at), keys.end.clone(), Expr::Get(values.at)];
        hidden.extend(entry.position.map(Expr::Get));
        let kind = format!("entries {}", entry.position.is_some());
        self.hide(&kind, hidden, vec![entry.key, entry.value]);
        let body = self.entry_round(s, entry, keys.at, values.at)?;
        let mut next = vec![keys.next(), values.next()];
        next.extend(entry.count());
        self.end_loop(keys.cond(), body, next, true);
        Ok(())
    }

    fn key_type(&self, s: &'a Node) -> R<Ty> {
        match s.target.get().map(|t| self.concrete(t)) {
            Some(Ty::Named(_, [k])) => Ok(*k),
            _ => internal("a loop over a map without keys"),
        }
    }

    fn step_of(&self, ty: Ty) -> R<i64> {
        Ok(8 * self.layouts.stride(ty.target())? as i64)
    }

    /// One round of a loop over the entries of a map, whose key and value lie at the
    /// addresses in two locals.
    fn entry_round(
        &mut self,
        s: &'a Node,
        entry: &Entry<'a>,
        key_at: Local,
        value_at: Local,
    ) -> R<Vec<Stmt>> {
        self.aside(|l| {
            let mark = l.vars.len();
            if let (Some(name), Some(i)) = (entry.names.position, entry.position) {
                let place = Place::Words(vec![Expr::Get(i)]);
                l.vars.push(Var::plain(name, Ty::I64, place));
            }
            let (key, value) = (Expr::Get(key_at), Expr::Get(value_at));
            match entry.names.key {
                Some(name) => {
                    l.loop_var(name, entry.key, key)?;
                    l.loop_var(entry.names.value, entry.value, value)?;
                }
                None => l.entry_var(entry, key, value)?,
            }
            l.round(&s.kids[1])?;
            l.vars.truncate(mark);
            Ok(())
        })
    }

    /// The variable for a whole entry, whose key and value lie at these addresses: the words of
    /// both. They still belong to the map.
    fn entry_var(&mut self, entry: &Entry<'a>, key: Expr, value: Expr) -> R<()> {
        let ty = entry.value.target();
        let mut words = Vec::new();
        for (at, part) in [(key, entry.key), (value, entry.value_type())] {
            let width = self.layouts.width(part.target())?;
            words.extend(Place::at(at).words(width));
        }
        let place = match self.layouts.has_map(ty) {
            // A map is worked on where it lies.
            true => {
                let block = self.local(words.len(), false);
                let place = Place::at(Expr::Addr(block, 0));
                self.write(place.clone(), words)?;
                place
            }
            false => Place::Words(words),
        };
        self.declare_seen(entry.names.value, entry.value, place, Self::loop_name)
    }

    /// A loop over the entries of a map in order, which lie in many short lists.
    fn for_ordered(&mut self, s: &'a Node, map: Place, entry: &Entry<'a>) -> R<()> {
        let map = self.steady_place(map);
        let key_step = self.step_of(entry.key)?;
        let lists = self.walk(map.word(0), 8);
        let [at, end] = [(); 2].map(|()| self.word_local());
        self.set(at, Expr::Const(0));
        self.set(end, Expr::Const(0));
        // What goes to the first entry of the next list.
        let list = self.word_local();
        let bytes = Expr::bin(Bin::Mul, Expr::Get(list).len(), Expr::Const(key_step));
        let mut enter = vec![
            Stmt::Set(list, Expr::Get(lists.at).load(0)),
            Stmt::Set(at, add(Expr::Get(list), 8)),
            Stmt::Set(end, Expr::bin(Bin::Add, Expr::Get(at), bytes)),
            lists.next(),
        ];
        let mut next = vec![Stmt::Set(at, add(Expr::Get(at), key_step))];
        next.extend(entry.count());
        let mut hidden = vec![Expr::Get(lists.at), lists.end.clone()];
        hidden.extend([at, end, list].map(Expr::Get));
        hidden.extend(entry.position.map(Expr::Get));
        let [values, value] = [(); 2].map(|()| self.word_local());
        self.set(values, add(map.word(1), 8));
        self.set(value, Expr::Const(0));
        enter.push(Stmt::Set(value, add(Expr::Get(values).load(0), 8)));
        enter.push(Stmt::Set(values, add(Expr::Get(values), 8)));
        let value_step = self.step_of(entry.value_type())?;
        next.push(Stmt::Set(value, add(Expr::Get(value), value_step)));
        hidden.extend([values, value].map(Expr::Get));
        self.out
            .push(Stmt::If(lists.cond(), enter.clone(), Vec::new()));
        self.enter_loop(&s.kids[1..], None)?;
        let kind = format!("ordered {}", entry.position.is_some());
        self.hide(&kind, hidden, vec![entry.key, entry.value]);
        let body = self.entry_round(s, entry, at, value)?;
        let is_over = Expr::bin(Bin::Eq, Expr::Get(at), Expr::Get(end));
        let go_on = vec![Stmt::If(lists.cond(), enter, Vec::new())];
        next.push(Stmt::If(is_over, go_on, Vec::new()));
        let cond = Expr::bin(Bin::Lt, Expr::Get(at), Expr::Get(end));
        self.end_loop(cond, body, next, true);
        Ok(())
    }
}
