//! Statements, blocks and loops.

use crate::ast::{is_value, Kind, Node};
use crate::defs::last_part;
use crate::names;
use crate::types::{is_tuple, Ty, LEN};

use super::binds::Source;
use super::context::{overlap, Cx, Flow, Held, Loop, Moved, Var};
use super::places::{Looked, Movable};
use super::types::Position;
use super::Checker;

impl<'s> Checker<'s> {
    /// A block whose value nobody takes.
    pub(super) fn block<'a>(&mut self, b: &'a Node, cx: &mut Cx<'a>) {
        self.block_with(b, None, cx);
    }

    /// A block; with `result`, its last child is a value of that type.
    pub(super) fn block_with<'a>(&mut self, b: &'a Node, result: Option<Ty>, cx: &mut Cx<'a>) {
        let scope = cx.scope.len();
        let held = cx.held.len();
        let mut yields = false;
        for i in 0..b.kids.len() {
            self.child(b, i, cx, |c, s, cx| {
                let last = i + 1 == b.kids.len();
                let value = is_value(s) || matches!(s.kind, Kind::If | Kind::Match);
                match result {
                    Some(want) if last && value => {
                        yields = true;
                        c.expect(s, want, "value of this block", cx);
                    }
                    _ => c.stmt(s, cx),
                }
            });
        }
        if result.is_some() && !yields && cx.flow.reachable {
            let msg = "this block has to end in a value, an expression without `;`".to_string();
            self.error(cx, "E0208", b, msg, None);
        }
        cx.scope.truncate(scope);
        cx.held.truncate(held);
    }

    pub(super) fn stmt<'a>(&mut self, s: &'a Node, cx: &mut Cx<'a>) {
        match s.kind {
            Kind::Let | Kind::LetMut | Kind::LetTuple => self.let_(s, cx),
            Kind::Assign => self.assign(s, cx),
            Kind::AssignIndex => self.assign_place(s, cx),
            Kind::AssignTuple => self.assign_tuple(s, cx),
            Kind::If => self.if_(s, None, cx),
            Kind::Match => self.match_(s, None, cx),
            Kind::While => self.while_(s, cx),
            Kind::Labeled => {
                cx.label = &s.val;
                self.child(s, 0, cx, Self::stmt);
            }
            Kind::ForRange | Kind::ForThrough => self.for_range(s, cx),
            Kind::ForEach => self.for_each(s, cx),
            Kind::Break | Kind::Continue => self.jump(s, cx),
            Kind::Return => self.return_(s, cx),
            Kind::ExprStmt => self.child(s, 0, cx, |c, e, cx| c.effect_of(e, cx)),
            _ => self.effect_of(s, cx),
        }
    }

    /// An expression whose value is not used.
    fn effect_of<'a>(&mut self, e: &'a Node, cx: &mut Cx<'a>) {
        let Some(looked) = self.look(e, None, cx) else {
            return;
        };
        if let (Ty::Named("result", _), None) = (cx.resolve(looked.ty), &looked.spot) {
            let msg = "this `result` may hold an error that nobody looks at; use `?`, `match` or `unwrap`, or drop it with `let _ = ..;`"
                .to_string();
            self.error(cx, "E0213", e, msg, None);
            return;
        }
        // `Err(why)?;` holds nothing, as nothing says what it would be.
        if let (Kind::Try, open @ Ty::Infer(_)) = (e.kind, cx.resolve(looked.ty)) {
            if e.kids[0].kind == Kind::Call && e.kids[0].val == "err" {
                cx.unify(open, Ty::Unit);
            }
        }
        if self.does_nothing(e, &looked, cx) {
            let what = match e.kind {
                Kind::Call => "this call does nothing but give a value, which nobody uses; put it somewhere, or drop it with `let _ = ..;`",
                _ => "nobody uses this value, and working it out does nothing else",
            };
            self.error(cx, "E0213", e, what.to_string(), None);
        }
    }

    /// Whether an expression could as well be left out when nobody takes its value.
    fn does_nothing(&self, e: &Node, looked: &Looked, cx: &Cx<'_>) -> bool {
        let ty = cx.resolve(looked.ty);
        // A raw operation of the runtime does what its number says.
        if self.sigs.runtime || ty == Ty::Unit || matches!(ty, Ty::Infer(i) if cx.is_never(i)) {
            return false;
        }
        match e.kind {
            Kind::Try | Kind::If | Kind::Match => false,
            // `m.entry(key).or_default();` adds the entry.
            Kind::Ref if e.val == "&mut" && looked.is_writable() => {
                self.freshen(&e.kids[0]);
                !matches!(
                    e.kids[0].target.get(),
                    Some(Ty::Named(super::places::FRESH, _))
                )
            }
            // `dbg!(a, b);`
            Kind::StructLit if is_tuple(&e.val) => !e.kids.iter().all(|part| {
                let given = part.kids.first().unwrap_or(part);
                matches!(given.target.get(), Some(Ty::Named("std::dbg", _)))
            }),
            Kind::Call => {
                let called = match e.target.get() {
                    Some(Ty::Named(name, _)) => name,
                    _ => return Self::only_gives(&e.val, cx),
                };
                let name = last_part(called);
                let stops = matches!(name, "unwrap" | "expect" | "unwrap_err");
                // It writes to the errors, and says so to nobody.
                let looks = called == "std::dbg" || called.starts_with("std::with_");
                let acts = self.sigs.function(called).is_some_and(|f| {
                    // One that takes the entry of a map changes the map.
                    let changes = |p: &Ty| {
                        let is_place = &mut |t| matches!(t, Ty::Ref(_, true) | Ty::Slice(_, true));
                        p.any(is_place)
                    };
                    !f.effects.is_empty()
                        || f.params.iter().any(changes)
                        || self.changes_unseen(called, &f.params)
                });
                !stops && !acts && !looks && !Self::is_of_chains(called)
            }
            _ => true,
        }
    }

    /// `let r = &place;` and `let r = &mut place;`: another name for the place, up to its
    /// last mention.
    fn let_borrow<'a>(&mut self, s: &'a Node, cx: &mut Cx<'a>) {
        let x = &s.kids[1];
        let mutable = x.val == "&mut";
        // `let mut at = &list;`, which can stand for another place later.
        let is_cursor = s.kind == Kind::LetMut;
        if is_cursor && !mutable && super::lending::gets_part(s, cx) {
            return self.let_part(s, cx);
        }
        let is_part = mutable && super::places::is_part(&x.kids[0]);
        if is_part && s.kind != Kind::Let {
            let msg = match is_cursor {
                true => "a name for a part of a list stands for this one part; write `let` without `mut`, and give the next part a name of its own",
                false => "a part of a list that is to change is not taken apart; change its elements by their index",
            };
            self.child(s, 1, cx, |c, x, cx| {
                c.error(cx, "E0403", x, msg.to_string(), None);
            });
            return;
        }
        let want = match s.kids[0].val.as_str() {
            "_" => None,
            _ => self.child(s, 0, cx, |c, t, cx| {
                c.check_type(t, Position::Parameter, cx)
            }),
        };
        if want.is_some_and(|want| self.led_let(s, want, cx)) {
            return;
        }
        let ty = self.child(s, 1, cx, |c, x, cx| {
            let looked = c.peel(x, want.map(Ty::target), cx)?;
            let got = cx.resolve(looked.ty);
            let Some(spot) = &looked.spot else {
                let fix = c.swap(cx, x, &x.kids[0], "leave out the `&`".to_string());
                let msg = "this value is made on the spot and lies nowhere, so there is nothing to borrow it from".to_string();
                c.error(cx, "E0403", x, msg, Some(fix));
                return Some((got, None));
            };
            if mutable && !c.writable(x, Some(spot), cx) {
                return None;
            }
            let fits = match want {
                Some(Ty::Slice(e, _)) => got.element().is_some_and(|g| cx.unify(*e, g)),
                // A look at a handle is one at the handle itself, whatever it leads to.
                Some(want) if got.leads_as(want.target()).is_some() => false,
                Some(want) => c.goes_into(x, want.target(), got, cx),
                None => true,
            };
            if !fits {
                let want = want.map_or(String::new(), Ty::name);
                let msg = format!("initial value: expected `{want}`, found `{}`", got.name());
                c.error(cx, "E0201", x, msg, None);
                return None;
            }
            // What is copied is copied, unless it is to be changed where it is.
            let is_list = matches!(got, Ty::Arr(..) | Ty::Slice(..));
            let ty = match got {
                _ if matches!(want, Some(Ty::Ref(Ty::Dyn(..), _))) => {
                    Ty::Ref(want.unwrap_or(got).target().leak(), mutable)
                }
                Ty::Slice(e, m) => Ty::Slice(e, m && mutable),
                _ if mutable || is_list || c.sigs.is_owned(got) => Ty::Ref(got.leak(), mutable),
                _ => got,
            };
            let lent = looked.var_and_path().filter(|_| ty != got || is_list);
            if let Some((var, path)) = lent.filter(|_| mutable) {
                c.may_write(var, path, "borrowed to be changed", x, cx);
            }
            if cx.is_lent_object(&looked) || got != ty.target() {
                cx.note_object(Some(ty));
            }
            Some((ty, lent.map(|(var, path)| (var, path.to_string()))))
        });
        if let Some((Some((var, path)), at)) = ty.clone().map(|(_, l)| l).zip(cx.path.last()) {
            cx.held.push(Held {
                var,
                path,
                mutable,
                by: format!("`{}`", s.val),
                taker: None,
                names: Some(names::all(&s.val).collect()),
                depth: cx.path.len() - 1,
                since: at.1 + 1,
                cursor: is_cursor.then(|| (cx.vars.len(), self.moves_to(s, cx))),
                is_part,
            });
        }
        let from = ty
            .as_ref()
            .and_then(|(_, l)| l.as_ref())
            .map(|(var, _)| *var);
        let ty = ty.map(|(t, _)| t);
        if let Some(t) = ty {
            cx.note(s, t);
        }
        let first = cx.vars.len();
        // What is copied is a variable like any other.
        let is_copy = is_cursor && !matches!(ty, Some(Ty::Ref(..)));
        let source = Source {
            mutable: is_copy,
            decl: None,
            lender: (!is_copy).then_some(x),
        };
        self.bind(&s.val, ty, s, source, cx);
        if is_cursor && !is_copy {
            cx.cursors.insert(first);
        }
        for var in first..cx.vars.len() {
            cx.origins.insert(var, from.into_iter().collect());
        }
    }

    /// `let mut rest = &list;` or `let mut rest = &list[1..];` where `rest = &rest[1..];` comes
    /// later.
    fn let_part<'a>(&mut self, s: &'a Node, cx: &mut Cx<'a>) {
        let written = match s.kids[0].val.as_str() {
            "_" => None,
            _ => self.child(s, 0, cx, |c, t, cx| {
                c.check_type(t, Position::Parameter, cx)
            }),
        };
        let want = match written {
            Some(Ty::Slice(e, _)) => Some(Ty::Vec(e)),
            Some(ty) => Some(ty.target()),
            None => None,
        };
        let since = cx.lent.len();
        let got = self.child(s, 1, cx, |c, x, cx| c.part(x, want, cx));
        let ty = got.map(|got| Ty::Ref(got.leak(), false));
        if let Some(ty) = ty {
            cx.note(s, ty);
            s.target.set(Ty::named(super::lending::OF_PARTS));
        }
        let var = cx.vars.len();
        let source = Source {
            mutable: false,
            decl: None,
            lender: Some(&s.kids[1]),
        };
        self.bind(&s.val, ty, s, source, cx);
        let Some(at) = cx.path.last().map(|p| p.1).filter(|_| ty.is_some()) else {
            return;
        };
        let held = cx.held.len();
        let by = format!("`{}`", s.val);
        Self::hold_lent(since, var, &by, (cx.path.len() - 1, at + 1), cx);
        let also = self.moves_to(s, cx);
        if cx.held.len() == held {
            // `&[]` is in nothing, so all there is to know is what it comes to later.
            cx.held.push(Held {
                var,
                path: String::new(),
                mutable: false,
                by,
                taker: None,
                names: Some(vec![&s.val]),
                depth: cx.path.len() - 1,
                since: at + 1,
                cursor: None,
                is_part: false,
            });
        }
        for h in &mut cx.held[held..] {
            h.cursor = Some((var, also.clone()));
        }
        cx.cursors.insert(var);
        cx.part_cursors.insert(var);
    }

    fn let_<'a>(&mut self, s: &'a Node, cx: &mut Cx<'a>) {
        // What stays where it is can still be taken apart to look at the parts.
        let stays = s.kind == Kind::LetTuple && cx.is_lent(&s.kids[1]);
        if (s.kids[1].kind == Kind::Ref || stays) && s.val != "_" {
            return self.let_borrow(s, cx);
        }
        // `let mut rest = if short { &list[..] } else { &list[1..] };`
        let has_ways = matches!(s.kids[1].kind, Kind::If | Kind::Match);
        if s.kind == Kind::LetMut && has_ways && super::lending::is_look(&s.kids[1]) {
            return self.let_part(s, cx);
        }
        let written = s.kids[0].val != "_";
        let want = if written {
            self.child(s, 0, cx, |c, t, cx| c.variable_type(t, cx))
        } else {
            None
        };
        // An array lies in the frame, where nobody frees what its elements own.
        let want = want.map(|t| match t {
            Ty::Arr(e, _) if self.sigs.is_owned(cx.resolve(*e)) => Ty::Vec(e),
            t => t,
        });
        Self::taken_over(s, cx);
        // A lambda in a variable looks at what is around it as long as it is needed.
        let is_lambda = s.kids[1].kind == Kind::Lambda && s.kind != Kind::LetTuple;
        let (outer, mark) = (cx.vars.len(), cx.mark());
        let since = cx.lent.len();
        cx.lends = is_lambda;
        cx.looks_around = false;
        let got = self.child(s, 1, cx, |c, x, cx| match x.kind {
            Kind::ArrayLit | Kind::ArrayRepeat if s.val != "_" && s.kind != Kind::LetTuple => {
                let ty = c.array(x, want, true, cx)?;
                cx.note(x, ty);
                Some(ty)
            }
            _ if s.val == "_" => c.look(x, want, cx).map(|l| l.ty),
            _ => c.value(x, want, cx),
        });
        let mut ty = match (written, want, got) {
            (true, Some(want), Some(got)) => {
                cx.goes_where_written(want, got);
                self.child(s, 1, cx, |c, x, cx| {
                    if !c.goes_into(x, want, got, cx) {
                        // `let counts: [u32; 26] = count(text);`: what a function gives is a
                        // list that knows its length by itself.
                        if let (Ty::Arr(e, _), Ty::Vec(g)) = (want, got) {
                            if cx.unify(*e, *g) {
                                let fix = c.declare_as(cx, Some(s), got);
                                let msg = "a function gives a `vec`".to_string();
                                c.error(cx, "E0201", x, msg, fix);
                                return;
                            }
                        }
                        c.mismatch(cx, x, want, got, "initial value");
                    }
                });
                if !self.sigs.runtime {
                    self.has_room_in(&s.kids[1], want, cx);
                }
                Some(want)
            }
            (true, want, _) => want,
            (false, _, got) => got.map(|t| cx.resolve(t)),
        };
        if let Some(open) = ty.filter(|t| t.is_open()) {
            let at = std::ptr::from_ref(s) as usize;
            self.open_lets.insert(at);
            if let Some(known) = self.known.get(&at) {
                let known = known.map(&mut |t| match t {
                    Ty::Infer(_) => Some(cx.fresh()),
                    Ty::Unkinded(_) => Some(cx.fresh_unkinded()),
                    _ => None,
                });
                cx.unify(open, known);
                ty = Some(cx.resolve(open));
            }
        }
        if ty == Some(Ty::Unit) && s.val != "_" {
            let msg = format!(
                "`{}` would hold nothing: this value is of type `unit`",
                s.val
            );
            self.error(cx, "E0207", s, msg, None);
            ty = None;
        }
        if let Some(t) = ty {
            cx.note(s, t);
        }
        let source = Source {
            mutable: s.kind == Kind::LetMut,
            decl: Some(s),
            lender: None,
        };
        let around = match is_lambda && cx.looks_around {
            true => Self::used_around(outer, mark, cx),
            false => Vec::new(),
        };
        if is_lambda && cx.looks_around {
            cx.closures.insert(cx.vars.len());
        }
        let var = cx.vars.len();
        self.bind(&s.val, ty, s, source, cx);
        if let (true, Some(ty)) = (crate::ast::is_unset(&s.kids[1]), ty) {
            cx.note_moved(Moved {
                var,
                path: String::new(),
                by: &s.kids[1],
                taker: None,
                ty,
            });
        }
        let Some(at) = cx.path.last().map(|p| p.1) else {
            return;
        };
        if ty.is_some_and(|t| super::iterators::chained(t).is_some()) {
            // What it uses stays as it is as long as it is used.
            let init = std::ptr::from_ref(&s.kids[1]) as usize;
            let used = cx.chains.get(&init).cloned().unwrap_or_default();
            let by = format!("`{}`", s.val);
            let below = (cx.path.len() - 1, at + 1);
            Self::hold_used(used, &by, Some(vec![&s.val]), below, cx);
        }
        if ty.is_some_and(super::lending::has_place) {
            let by = format!("`{}`", s.val);
            let held = cx.held.len();
            Self::hold_lent(since, var, &by, (cx.path.len() - 1, at + 1), cx);
            if s.kind == Kind::LetMut {
                let also = self.moves_to(s, cx);
                for h in &mut cx.held[held..] {
                    h.cursor = Some((var, also.clone()));
                }
                if matches!(ty, Some(Ty::Ref(..))) {
                    cx.cursors.insert(var);
                }
            }
        }
        for a in around {
            cx.held.push(Held {
                var: a.var,
                path: a.path,
                mutable: a.changes,
                by: format!("`{}`", s.val),
                taker: None,
                names: Some(vec![&s.val]),
                depth: cx.path.len() - 1,
                since: at + 1,
                cursor: None,
                is_part: false,
            });
        }
    }

    fn return_<'a>(&mut self, s: &'a Node, cx: &mut Cx<'a>) {
        let ret = cx.resolve(cx.ret);
        if s.kids.is_empty() {
            if !cx.unify(ret, Ty::Unit) {
                let msg = format!("this function returns a `{}`", ret.name());
                self.error(cx, "E0204", s, msg, None);
            }
        } else if ret == Ty::Unit {
            let got = self.child(s, 0, cx, |c, x, cx| c.look(x, None, cx));
            // `return f();` where `f` returns nothing either is fine.
            if got.is_some_and(|l| !cx.unify(l.ty, Ty::Unit)) {
                let msg = "this function returns nothing; declare what it returns with `-> type`"
                    .to_string();
                self.error(cx, "E0204", s, msg, None);
            }
        } else {
            self.child(s, 0, cx, |c, x, cx| {
                let since = cx.lent.len();
                let got = c.value(x, Some(ret), cx);
                if let Some(got) = got {
                    cx.goes_where_written(ret, got);
                    let fits = c.goes_into(x, ret, got, cx);
                    if !fits && !c.returns_chain(x, ret, cx.resolve(got), cx) {
                        c.mismatch(cx, x, ret, got, "returned value");
                    }
                }
                c.has_room_in(x, ret, cx);
                if super::lending::has_place(ret) {
                    c.outlive_the_call(x, since, cx);
                }
            });
        }
        cx.stop();
    }

    fn jump<'a>(&mut self, s: &'a Node, cx: &mut Cx<'a>) {
        let at = match s.val.as_str() {
            "" => cx.loops.len().checked_sub(1),
            label => cx.loops.iter().rposition(|l| l.label == label),
        };
        let Some(at) = at else {
            let msg = match s.val.as_str() {
                "" => format!("`{}` outside of a loop", s.kind.name()),
                label => format!("there is no loop around this with the label `'{label}`"),
            };
            self.error(cx, "E0209", s, msg, None);
            cx.stop();
            return;
        };
        let result = cx.loops[at].result.filter(|_| s.kind == Kind::Break);
        match (s.kids.is_empty(), result) {
            (true, None) => {}
            (false, Some(ty)) => {
                self.child(s, 0, cx, |c, x, cx| {
                    c.expect(x, ty, "value of the loop", cx)
                });
            }
            (true, Some(_)) => {
                let msg = "another `break` gives this loop a value, so this one has to as well";
                self.error(cx, "E0208", s, msg.to_string(), None);
            }
            (false, None) => {
                let msg = "only a `loop` can have a value; a `for` or a `while` may end without a `break`";
                self.error(cx, "E0208", s, msg.to_string(), None);
            }
        }
        let flow = cx.flow.clone();
        match s.kind {
            Kind::Break => cx.loops[at].breaks.push(flow),
            _ => cx.loops[at].continues.push(flow),
        }
        cx.stop();
    }

    // ---- if ---------------------------------------------------------------

    /// `if` as a statement, or with `result` as a value of that type.
    pub(super) fn if_<'a>(&mut self, n: &'a Node, result: Option<Ty>, cx: &mut Cx<'a>) {
        self.child(n, 0, cx, |c, x, cx| c.expect(x, Ty::Bool, "condition", cx));
        let before = cx.flow.clone();
        self.child(n, 1, cx, |c, b, cx| c.block_with(b, result, cx));
        let after = std::mem::replace(&mut cx.flow, before);
        if n.kids.len() == 3 {
            self.child(n, 2, cx, |c, b, cx| match (b.kind, result) {
                (Kind::If, Some(want)) => {
                    c.expect(b, want, "value of this branch", cx);
                }
                (Kind::If, None) => c.if_(b, None, cx),
                _ => c.block_with(b, result, cx),
            });
        } else if result.is_some() {
            let msg = "an `if` that gives a value needs an `else`".to_string();
            self.error(cx, "E0208", n, msg, None);
        }
        let other = std::mem::replace(&mut cx.flow, after);
        cx.flow = cx.flow.clone().join(other);
    }

    /// The type of the value the branches of `n` end in.
    pub(super) fn if_value<'a>(
        &mut self,
        n: &'a Node,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        self.branches(want, cx, |c, result, cx| c.if_(n, Some(result), cx))
    }

    pub(super) fn match_value<'a>(
        &mut self,
        n: &'a Node,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        self.branches(want, cx, |c, result, cx| c.match_(n, Some(result), cx))
    }

    fn branches<'a>(
        &mut self,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
        check: impl FnOnce(&mut Self, Ty, &mut Cx<'a>),
    ) -> Option<Ty> {
        let result = match want {
            Some(t) => t,
            None => cx.fresh(),
        };
        let before = self.diags.len();
        check(self, result, cx);
        if !cx.flow.reachable {
            let never = cx.fresh_never();
            cx.unify(result, never);
        }
        let ty = cx.resolve(result);
        // After an error in a branch the type may never become known.
        (self.diags.len() == before || !ty.is_open()).then_some(ty)
    }

    // ---- loops ------------------------------------------------------------

    /// A `loop` that a `break` gives a value.
    pub(super) fn loop_value<'a>(
        &mut self,
        n: &'a Node,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        self.branches(want, cx, |c, result, cx| {
            let before = cx.flow.clone();
            cx.label = &n.val;
            Self::enter_loop(cx);
            if let Some(l) = cx.loops.last_mut() {
                l.result = Some(result);
            }
            c.child(n, 0, cx, Self::block);
            c.leave_loop(&before, None, cx);
        })
    }

    fn enter_loop(cx: &mut Cx<'_>) {
        let label = std::mem::take(&mut cx.label);
        cx.loops.push(Loop {
            label,
            result: None,
            vars: cx.vars.len(),
            breaks: Vec::new(),
            continues: Vec::new(),
            uses: Vec::new(),
            mark: cx.mark(),
        });
    }

    /// Joins every way out of the innermost loop. `before` is what held when the
    /// loop was reached, and `skip` when it ends without a `break` after a check
    /// that came first; `None` when it only ends by a `break`.
    fn leave_loop<'a>(&mut self, before: &Flow<'a>, skip: Option<Flow<'a>>, cx: &mut Cx<'a>) {
        let Some(l) = cx.loops.pop() else {
            return;
        };
        let depth = cx.loops.len();
        let mut back = l
            .continues
            .into_iter()
            .fold(cx.flow.clone(), |a, b| a.join(b));
        if back.reachable {
            for m in back
                .moved
                .iter()
                .filter(|m| m.var < l.vars && !before.has(m) && cx.is_away(m))
                .cloned()
                .collect::<Vec<_>>()
            {
                let needed = l
                    .uses
                    .iter()
                    .any(|(var, path)| *var == m.var && overlap(path, &m.path));
                let is_moved = self.sigs.is_owned(cx.resolve(m.ty));
                if needed && is_moved && !cx.look_instead(m.taker) {
                    self.moved_in_loop(&m, cx);
                    // Said once, it need not be said again after the loop.
                    back.moved.retain(|o| o.var != m.var);
                }
            }
        }
        let back_moved: Vec<Moved<'a>> = match back.reachable {
            true => back
                .moved
                .iter()
                .filter(|m| m.var < l.vars)
                .cloned()
                .collect(),
            false => Vec::new(),
        };
        let mut out = match skip {
            Some(skip) => skip.join(back),
            None => Flow {
                reachable: false,
                ..back
            },
        };
        for mut b in l.breaks {
            // Not in the first round it leaves the loop without what the ones before took.
            let later = back_moved
                .iter()
                .filter(|m| !b.renewed.contains(&(m.var, depth)) && !b.has(m))
                .cloned()
                .collect::<Vec<_>>();
            b.moved.extend(later);
            out = out.join(b);
        }
        out.renewed.retain(|(_, d)| *d < depth);
        cx.flow = out;
    }

    fn while_<'a>(&mut self, s: &'a Node, cx: &mut Cx<'a>) {
        let before = cx.flow.clone();
        Self::enter_loop(cx);
        self.child(s, 0, cx, |c, x, cx| c.expect(x, Ty::Bool, "condition", cx));
        let cond = &s.kids[0];
        let forever = cond.kind == Kind::Bool && cond.val == "true";
        let skip = (!forever).then(|| cx.flow.clone());
        self.child(s, 1, cx, Self::block);
        self.leave_loop(&before, skip, cx);
    }

    fn for_range<'a>(&mut self, s: &'a Node, cx: &mut Cx<'a>) {
        let ty = self.both_ends(s, cx);
        let before = cx.flow.clone();
        let scope = cx.scope.len();
        Self::enter_loop(cx);
        cx.declare(Var {
            name: &s.val,
            ty: Some(ty),
            mutable: false,
            decl: None,
            lender: None,
            of: None,
            taker: None,
        });
        self.child(s, 2, cx, Self::block);
        cx.scope.truncate(scope);
        self.leave_loop(&before, Some(before.clone()), cx);
    }

    /// `for x in items { }`, `for i, x in items { }`, `for key, value in map { }`
    fn for_each<'a>(&mut self, s: &'a Node, cx: &mut Cx<'a>) {
        let items = &s.kids[0];
        let lent = items.kind == Kind::Ref;
        let since = cx.lent.len();
        let start = cx.mark();
        let looked = self.child(s, 0, cx, |c, x, cx| c.peel(x, None, cx));
        let is_call = |n: &Node| n.kind == Kind::Call || lent && n.kids[0].kind == Kind::Call;
        let used = start..if is_call(items) { cx.mark() } else { start };
        let looked = looked.map(|l| self.through(&s.kids[0], l, cx));
        if let Some(looked) = looked.as_ref().filter(|l| {
            let ty = cx.resolve(l.ty);
            self.is_chain(ty) || super::iterators::gone_through(self.sigs, ty).is_some()
        }) {
            self.for_chain(s, looked.clone(), cx);
            return;
        }
        let (mut first, mut second) = names::of_loop(&s.val);
        let mut position = None;
        let apart = looked
            .as_ref()
            .and_then(|l| Some((l.clone(), self.goes_apart(l, lent, cx)?)));
        if let Some((looked, types)) = apart {
            return self.for_apart(s, &looked, types, cx);
        }
        let shape = looked.and_then(|l| self.elements(s, lent, &l, cx).map(|e| (l, e)));
        let mut held = None;
        let mut taker = None;
        let (mut key_ty, mut value_ty) = (Some(LEN), None);
        if let Some((looked, elements)) = &shape {
            (key_ty, value_ty) = (Some(elements.key), Some(elements.value));
            if elements.taken {
                taker = looked.var().map(|_| cx.new_taker(items));
                self.child(s, 0, cx, |c, x, cx| c.take(x, looked, taker, cx));
            }
            held = looked.var_and_path().map(|(var, path)| Held {
                var,
                path: path.to_string(),
                mutable: matches!(elements.value, Ty::Ref(_, true)),
                by: "the loop around this".to_string(),
                taker,
                names: None,
                depth: 0,
                since: 0,
                cursor: None,
                is_part: false,
            });
            if elements.is_map {
                let entry = names::of_entry(&s.val);
                (position, first, second) = (entry.position, entry.key, entry.value);
                if first.is_none() {
                    value_ty = self.entry_type(s, elements, cx);
                }
            }
            if let (Some(k), Some(v)) = (key_ty, value_ty) {
                cx.note(s, v);
                // Lowering goes by this word, not by what the elements turn out to be.
                let how = if elements.taken { TAKEN } else { "" };
                cx.note_target(s, how, &[k]);
            }
        }
        let before = cx.flow.clone();
        let scope = cx.scope.len();
        Self::enter_loop(cx);
        let holds = held.is_some();
        let held_before = cx.held.len();
        // A list of places keeps what these are in.
        let elem = shape.as_ref().map(|(_, e)| cx.resolve(e.value));
        if self.sigs.has_destructors() && elem.is_some_and(super::lending::has_place) {
            let lent: Vec<(usize, String, bool)> = cx.lent[since..].to_vec();
            for (var, path, mutable) in lent {
                cx.held.push(Held {
                    var,
                    path,
                    mutable,
                    by: "the loop around this".to_string(),
                    taker: None,
                    names: None,
                    depth: 0,
                    since: 0,
                    cursor: None,
                    is_part: false,
                });
            }
        }
        let items_var = shape.as_ref().and_then(|(l, _)| l.var());
        // The position, the key and the bytes of a string cannot be changed in any case.
        let is_list = shape.is_some_and(|(l, _)| {
            let ty = cx.resolve(l.ty);
            ty.element().is_some() || matches!(ty, Ty::Named("deque", _))
        });
        let lender = (holds && taker.is_none() && is_list).then_some(items);
        cx.held.extend(held);
        let source = |lender| Source {
            mutable: false,
            decl: None,
            lender,
        };
        if let Some(position) = position {
            self.bind(position, Some(LEN), s, source(None), cx);
        }
        if let Some(first) = first {
            self.bind(first, key_ty, s, source(None), cx);
        }
        let from = cx.vars.len();
        self.bind(second, value_ty, s, source(lender), cx);
        if let Some(var) = items_var {
            for bound in from..cx.vars.len() {
                cx.origins.insert(bound, vec![var]);
            }
        }
        if let Some(taker) = taker {
            cx.found_by(taker, s);
            for var in from..cx.vars.len() {
                if cx.vars[var].ty.is_some_and(|t| self.sigs.is_owned(t)) {
                    cx.bound_by(taker, var);
                }
            }
        }
        let inside = cx.mark();
        self.child(s, 1, cx, Self::block);
        self.note_changes(s, used, inside..cx.mark(), cx);
        cx.scope.truncate(scope);
        cx.held.truncate(held_before);
        self.leave_loop(&before, Some(before.clone()), cx);
    }

    /// The same for a collection that the loop takes over, one value after the other.
    fn for_apart<'a>(
        &mut self,
        s: &'a Node,
        looked: &Looked,
        (key, value): (Ty, Ty),
        cx: &mut Cx<'a>,
    ) {
        self.child(s, 0, cx, |c, x, cx| c.consume(x, looked, cx));
        let is_map = matches!(cx.resolve(looked.ty), Ty::Named("map" | "BTreeMap", _));
        let names = names::taken_apart(&s.val, is_map);
        cx.note(s, value);
        cx.note_target(s, APART, &[key]);
        let before = cx.flow.clone();
        let scope = cx.scope.len();
        Self::enter_loop(cx);
        let source = Source {
            mutable: false,
            decl: None,
            lender: None,
        };
        if let Some(position) = names.position {
            self.bind(position, Some(LEN), s, source, cx);
        }
        let one = match names.key {
            Some(name) => {
                self.bind(name, Some(key), s, source, cx);
                Some(value)
            }
            None if is_map => Ty::tuple(&[key, value]),
            None => Some(value),
        };
        self.bind(names.value, one, s, source, cx);
        self.child(s, 1, cx, Self::block);
        cx.scope.truncate(scope);
        self.leave_loop(&before, Some(before.clone()), cx);
    }

    /// The type of an entry of a map that has one name: a look at its key and its value, which
    /// lie apart from each other, so neither can be changed through it.
    fn entry_type(&mut self, s: &Node, of: &Elements, cx: &mut Cx<'_>) -> Option<Ty> {
        if matches!(of.value, Ty::Ref(_, true)) {
            let msg = "the key and the value of an entry that changes have a name each: `for (key, value) in map.iter_mut()`";
            cx.path.push((Kind::ForEach, 0));
            self.error(cx, "E0407", &s.kids[0], msg.to_string(), None);
            cx.path.pop();
            return None;
        }
        let entry = Ty::tuple(&[of.key.target(), of.value.target()])?;
        Some(match self.sigs.is_owned(entry) {
            true => Ty::Ref(entry.leak(), false),
            false => entry,
        })
    }

    /// Whether what these fields of a value lead to owns something.
    fn owns_at(&self, ty: Ty, path: &str) -> bool {
        let mut ty = ty.target();
        for field in path.split('.').filter(|f| !f.is_empty()) {
            let part = match (ty, ty.tuple_parts()) {
                (_, Some(parts)) => field
                    .parse()
                    .ok()
                    .and_then(|i: usize| parts.get(i).copied()),
                (Ty::Named(name, args), _) => self.sigs.type_def(name).and_then(|def| {
                    let member = def.members.iter().find(|m| m.name == field)?;
                    Some(
                        self.sigs
                            .filled(member.slots.first()?.ty, &def.generics, args),
                    )
                }),
                _ => None,
            };
            let Some(part) = part else {
                return true;
            };
            ty = part.target();
        }
        self.sigs.is_owned(ty)
    }

    /// Notes a loop over a call that uses a variable which the rounds of the loop change.
    fn note_changes(
        &self,
        s: &Node,
        used: std::ops::Range<usize>,
        inside: std::ops::Range<usize>,
        cx: &mut Cx<'_>,
    ) {
        if used.is_empty() {
            return;
        }
        let used = cx.logged(used);
        let changes = cx.logged(inside);
        // A number was read before the first round.
        let is_owned = |a: &&super::context::Access| {
            let ty = cx.vars[a.var].ty.map(|t| cx.resolve(t));
            ty.is_none_or(|ty| self.owns_at(ty, &a.path))
        };
        let changes = changes.iter().filter(|a| a.write && a.taker.is_none());
        let changes = changes.filter(is_owned);
        let is_used = |a: &&super::context::Access| {
            let mut all = used.iter();
            all.any(|u| u.var == a.var && super::overlap(&u.path, &a.path))
        };
        let at = std::ptr::from_ref(s) as usize;
        let places = changes.filter(is_used).map(|a| cx.named(a.var, &a.path));
        let places: Vec<(usize, String)> = places.map(|place| (at, place)).collect();
        cx.changed_by.extend(places);
    }

    /// The same for what gives its values one by one, and for a type of the program that says
    /// what a loop goes through.
    fn for_chain<'a>(&mut self, s: &'a Node, looked: Looked, cx: &mut Cx<'a>) {
        let items = &s.kids[0];
        let ty = cx.resolve(looked.ty);
        let mut how = TAKEN;
        let mut used = Vec::new();
        let elem =
            match super::iterators::gone_through(self.sigs, ty).filter(|_| !self.is_chain(ty)) {
                Some((function, gives)) => {
                    how = function;
                    if let Some((var, path)) = looked.var_and_path() {
                        used.push((var, path.to_string(), false));
                    }
                    self.values_of(gives)
                }
                None => {
                    let elem = cx.fresh();
                    used = self.child(s, 0, cx, |c, x, cx| {
                        c.gone_through(x, elem, Some(looked.clone()), false, cx)
                    });
                    Some(cx.resolve(elem))
                }
            };
        let changes = items.kind == Kind::Ref && items.val == "&mut" && how != TAKEN;
        if changes && self.sigs.has_own(ty, crate::parser::CHANGED) {
            // What an `impl IntoIterator for &mut Name` goes through.
            let lent = Node::new(
                Kind::Call,
                format!(".{}", crate::parser::CHANGED),
                vec![items.kids[0].clone()],
            );
            let better = Node::new(Kind::Ref, "&mut", vec![lent]);
            self.child(s, 0, cx, |c, x, cx| {
                let how = "go through the list that it lends".to_string();
                let fix = c.swap(cx, x, &better, how);
                let msg = format!("a loop changes what a list has, and not a `{}`", ty.name());
                c.error(cx, "E0201", x, msg, Some(fix));
            });
            return;
        }
        let Some(elem) = elem.filter(|_| items.val != "&mut" || how == TAKEN) else {
            let msg = format!("a loop cannot change what is in a `{}`; go through a list in it, as in `for x in &mut value.items`", ty.name());
            self.child(s, 0, cx, |c, x, cx| c.error(cx, "E0407", x, msg, None));
            return;
        };
        cx.note(s, elem);
        cx.note_target(s, how, &[Ty::I64]);
        let (first, second) = names::of_loop(&s.val);
        let before = cx.flow.clone();
        let (scope, held) = (cx.scope.len(), cx.held.len());
        Self::enter_loop(cx);
        Self::hold_used(used, "the loop around this", None, (0, 0), cx);
        let source = Source {
            mutable: false,
            decl: None,
            lender: None,
        };
        if let Some(first) = first {
            self.bind(first, Some(LEN), s, source, cx);
        }
        self.bind(second, Some(elem), s, source, cx);
        self.child(s, 1, cx, Self::block);
        cx.scope.truncate(scope);
        cx.held.truncate(held);
        self.leave_loop(&before, Some(before.clone()), cx);
    }

    /// What a loop over `items` gives in every round.
    fn elements(
        &mut self,
        s: &Node,
        lent: bool,
        items: &Looked,
        cx: &mut Cx<'_>,
    ) -> Option<Elements> {
        let ty = cx.resolve(items.ty);
        // The values of these are only ever looked at.
        let stays = matches!(
            ty.target(),
            Ty::Named("set" | "BTreeSet" | "heap" | "BinaryHeap" | "range", _) | Ty::String
        );
        let mutable = if lent {
            s.kids[0].val == "&mut"
        } else {
            !stays && self.changes_lent(s, items, false, cx)
        };
        if mutable {
            cx.path.push((Kind::ForEach, 0));
            let fine = self.writable(&s.kids[0], items.spot.as_ref(), cx);
            cx.path.pop();
            if !fine {
                return None;
            }
        }
        // Without `&`, a list of this function hands its elements over; a value made
        // on the spot always does.
        let own = !lent
            && items
                .spot
                .as_ref()
                .is_none_or(|s| s.movable == Movable::Yes)
            && items
                .var_and_path()
                .is_none_or(|(v, path)| cx.holder(v, path).is_none());
        let on_the_spot = items.spot.is_none();
        let view = |c: &Self, t: Ty| {
            if mutable {
                Ty::Ref(t.leak(), true)
            } else if c.sigs.is_owned(t) {
                Ty::Ref(t.leak(), false)
            } else {
                t
            }
        };
        match ty {
            Ty::Vec(e) => {
                let e = *e;
                // What was only made to be looked at goes when the loop is over, which shows.
                let stays = lent && self.sigs.shows_end(e);
                let taken = (own || on_the_spot && !stays) && self.sigs.is_owned(e);
                Some(Elements {
                    key: LEN,
                    value: if taken { e } else { view(self, e) },
                    taken,
                    is_map: false,
                })
            }
            Ty::Arr(e, _) | Ty::Slice(e, _) => Some(Elements {
                key: LEN,
                value: view(self, *e),
                taken: false,
                is_map: false,
            }),
            Ty::String if !mutable => Some(Elements {
                key: LEN,
                value: Ty::I64,
                taken: false,
                is_map: false,
            }),
            Ty::Named("range", [kind]) if !mutable => Some(Elements {
                key: LEN,
                value: *kind,
                taken: false,
                is_map: false,
            }),
            Ty::Named("set" | "BTreeSet" | "heap" | "BinaryHeap", [t]) if !mutable => {
                Some(Elements {
                    key: LEN,
                    value: view(self, *t),
                    taken: false,
                    is_map: false,
                })
            }
            Ty::Named("deque", [t]) => Some(Elements {
                key: LEN,
                value: view(self, *t),
                taken: false,
                is_map: false,
            }),
            // Each round waits for the next value. Without `&` the loop takes the receiver
            // over, so that the senders see its end.
            Ty::Named("receiver", [t]) => {
                self.need_effect(cx, s, "recv", "io");
                Some(Elements {
                    key: LEN,
                    value: *t,
                    taken: own || on_the_spot,
                    is_map: false,
                })
            }
            Ty::Named("map" | "BTreeMap", [k, v]) => Some(Elements {
                key: if self.sigs.is_owned(*k) {
                    Ty::Ref(k, false)
                } else {
                    *k
                },
                value: view(self, *v),
                taken: false,
                is_map: true,
            }),
            _ => {
                if self.led_loop(s, ty, cx) {
                    return None;
                }
                let hint = match ty {
                    Ty::I64 => "; to count, write `for i in 0..n`",
                    Ty::Named("option" | "result", _) => "; look inside with `if let`",
                    Ty::Named("set" | "BTreeSet", _) => {
                        " to change; the values of a set stay as they are"
                    }
                    _ => "",
                };
                let msg = format!(
                    "a loop goes over a `vec`, an array, a string, a `map`, a `set` or a range, found `{}`{hint}",
                    ty.name()
                );
                cx.path.push((Kind::ForEach, 0));
                let items = match &s.kids[0] {
                    r if r.kind == Kind::Ref => &r.kids[0],
                    items => items,
                };
                let list = match ty {
                    Ty::Named("option" | "result", _) if s.kids[0].val != "&mut" => Some(".to_vec"),
                    // Its elements are where they are only as one list.
                    Ty::Named("deque", _) => Some(".make_contiguous"),
                    _ => None,
                };
                // Which list is meant is plain, so nobody has to be asked.
                let code = if list.is_some() { "E0201" } else { "E0407" };
                let fix = list.map(|function| {
                    let list = Node::new(Kind::Call, function, vec![items.clone()]);
                    self.swap(cx, &s.kids[0], &list, "go through a list of it".to_string())
                });
                self.error(cx, code, &s.kids[0], msg, fix);
                cx.path.pop();
                None
            }
        }
    }
}

/// The note on a loop that takes over the list it goes through.
pub(crate) const TAKEN: &str = "taken";

/// The note on a loop that takes one value after the other out of what it takes over, which is
/// no list. Nothing else has this name.
pub(crate) const APART: &str = "taken apart";

struct Elements {
    /// The position, or the key in a map.
    key: Ty,
    value: Ty,
    /// The loop takes the list over, element by element.
    taken: bool,
    is_map: bool,
}
