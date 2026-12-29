//! Functions that a thread runs. Such a one takes along what it uses, since nobody knows how
//! long the variables around it stay: numbers are copied, everything else is moved. Only the
//! threads of a scope, which waits for them, can use what was there before the scope, and
//! then only one of them can change it.

use crate::ast::{Kind, Node};
use crate::types::Ty;

use super::context::{overlap, Cx, Moved, Var};
use super::lambdas::Around;
use super::Checker;

/// `thread::scope(|s| { .. })` around the current point.
pub(super) struct ThreadScope<'a> {
    /// The first variable of its lambda. Those before it outlive all of its threads.
    first: usize,
    /// What its threads were lent so far.
    lent: Vec<Lending<'a>>,
}

/// Part of a variable that a thread of a scope uses until the scope is over.
struct Lending<'a> {
    var: usize,
    path: String,
    changes: bool,
    /// The lambda of the thread.
    by: &'a Node,
    /// The part of the log about the thread itself.
    own: std::ops::Range<usize>,
    /// Where the rounds start in each of which there is another such thread.
    repeats: Option<usize>,
    /// Every one of those gets another element of the variable.
    is_each: bool,
}

/// How a thread gets a variable that it takes along.
#[derive(Clone, Copy, PartialEq)]
enum How {
    /// The value itself, or a copy of a plain one.
    Own,
    /// A copy, of what is only lent to the function.
    Copy,
}

impl How {
    /// The mark before the name in the note for the lowering.
    fn mark(self) -> char {
        match self {
            How::Own => '=',
            How::Copy => '+',
        }
    }
}

impl<'s> Checker<'s> {
    /// Declares what the lambda `n` of a thread takes along as variables of its own, and
    /// says how each gets there, for the lowering, with its type.
    pub(super) fn taken_along<'a>(
        &mut self,
        n: &'a Node,
        in_scope: bool,
        cx: &mut Cx<'a>,
    ) -> (Vec<String>, Vec<Ty>) {
        let first = match cx.scopes.last().filter(|_| in_scope) {
            Some(scope) => scope.first,
            // The library waits for the threads that it lends something.
            None if self.sigs.runtime => cx.vars.len(),
            None => 0,
        };
        let mut notes = Vec::new();
        let mut types = Vec::new();
        let mut inside = Vec::new();
        for var in cx.mentioned_in(n) {
            let Some(ty) = cx.vars[var].ty.map(|t| cx.resolve(t)) else {
                continue;
            };
            let is_plain =
                !matches!(ty, Ty::Ref(..) | Ty::Slice(..) | Ty::Arr(..)) && !self.sigs.is_owned(ty);
            // `move` makes a copy of a number even where it could be lent.
            if var < first && !(is_plain && n.val == "move") || self.is_lent_on(var, first, cx) {
                continue;
            }
            let Some((how, own)) = self.goes_along(n, var, ty, cx) else {
                continue;
            };
            let v = &cx.vars[var];
            notes.push(format!("{}{}", how.mark(), v.name));
            types.push(own);
            inside.push(Var {
                name: v.name,
                ty: Some(own),
                mutable: v.mutable,
                decl: v.decl,
                lender: None,
                of: None,
                taker: None,
            });
        }
        for var in inside {
            cx.declare(var);
        }
        (notes, types)
    }

    /// Whether a variable of the lambda of a scope is only another name for something that
    /// was there before the scope, or for a part of that.
    fn is_lent_on(&self, var: usize, first: usize, cx: &Cx<'_>) -> bool {
        let v = &cx.vars[var];
        let is_borrow = matches!(
            v.ty.map(|t| cx.resolve(t)),
            Some(Ty::Ref(..) | Ty::Slice(..))
        );
        is_borrow && v.of.is_some_and(|of| of < first)
    }

    /// How a thread can have a variable for itself, and the type it has there. Reports one it
    /// cannot have.
    fn goes_along<'a>(
        &mut self,
        n: &'a Node,
        var: usize,
        ty: Ty,
        cx: &mut Cx<'a>,
    ) -> Option<(How, Ty)> {
        let name = cx.vars[var].name;
        if cx.closures.contains(&var) {
            let msg = format!(
                "`{name}` uses variables from around it, so it cannot go to a thread; write what it does into the thread itself"
            );
            self.error(cx, "E0408", n, msg, None);
            return None;
        }
        if let Some(lock) = self.sigs.stays_in_thread(ty.target()) {
            let msg = format!(
                "`{name}` is a `{}`, which stays in the thread that made it; let the other thread lock for itself",
                lock.name()
            );
            self.error(cx, "E0408", n, msg, None);
            return None;
        }
        self.still_there(n, var, "", cx);
        cx.note_use(var, "");
        cx.note_look(var, "");
        let is_param = var < cx.f.kids[0].kids.len();
        match ty {
            Ty::Arr(e, _) => return Some((How::Copy, Ty::Vec(e))),
            Ty::Ref(t, _) if !self.sigs.is_owned(*t) => return Some((How::Own, *t)),
            // A loop, a `match` or a lambda of this function looks at it. What it is part of
            // cannot be handed over, so the thread gets this part for itself.
            Ty::Ref(t, false) if !is_param && self.sigs.without_copy(*t).is_none() => {
                return Some((How::Copy, *t));
            }
            Ty::Ref(..) | Ty::Slice(..) => {
                let msg = format!(
                    "`{name}` is only lent to this function, and the thread can go on longer than that; give it a copy of its own: `let {name} = {name}.clone();`"
                );
                self.error(cx, "E0408", n, msg, None);
                return None;
            }
            _ => {}
        }
        if !self.sigs.is_owned(ty) {
            return Some((How::Own, ty));
        }
        if let Ty::Named(name @ ("SocketAddr" | "IpAddr"), _) = ty {
            // These are copied wherever they go in Rust.
            if self.sigs.is_library_type(name) {
                return Some((How::Copy, ty));
            }
        }
        if var < cx.outside {
            let msg = format!(
                "`{name}` belongs to what is around this lambda, which can run more than once; give each thread a copy: `let {name} = {name}.clone();` in the lambda"
            );
            self.error(cx, "E0408", n, msg, None);
            return None;
        }
        self.may_write(var, "", "moved", n, cx);
        cx.note_write(var, "", None);
        cx.note_moved(Moved {
            var,
            path: String::new(),
            by: n,
            taker: None,
            ty,
        });
        Some((How::Own, ty))
    }

    /// The function in a variable that can run only once is about to.
    pub(super) fn used_up<'a>(&mut self, n: &'a Node, var: usize, ty: Ty, cx: &mut Cx<'a>) {
        self.still_there(n, var, "", cx);
        cx.note_use(var, "");
        let is_own = !matches!(cx.vars[var].ty, Some(Ty::Ref(..))) && var >= cx.outside;
        if !is_own {
            let msg = format!(
                "`{}` can run only once, so it has to be taken over first: it is only lent here",
                cx.vars[var].name
            );
            self.error(cx, "E0408", n, msg, None);
            return;
        }
        self.may_write(var, "", "moved", n, cx);
        cx.note_write(var, "", None);
        cx.note_moved(Moved {
            var,
            path: String::new(),
            by: n,
            taker: None,
            ty,
        });
    }

    /// Reports a function for `par_map` that changes something around it.
    pub(super) fn runs_side_by_side<'a>(&mut self, f: &'a Node, cx: &mut Cx<'a>) {
        let changed = match (f.kind, f.target.get()) {
            (Kind::Lambda, Some(Ty::Named(names, _))) => names.split_whitespace().next(),
            (Kind::Var, _) => {
                let by = format!("`{}`", f.val);
                let held = cx.held.iter().find(|h| h.mutable && h.by == by);
                held.map(|h| cx.vars[h.var].name)
            }
            _ => None,
        };
        if let Some(name) = changed {
            let msg = format!(
                "this runs for many elements at the same time, so it cannot change `{name}`; give back a value for each element, or keep `{name}` in a `Mutex` or an atomic number"
            );
            self.error(cx, "E0404", f, msg, None);
        }
    }

    // ---- scopes ----------------------------------------------------------------------

    pub(super) fn enter_scope(cx: &mut Cx<'_>) {
        cx.scopes.push(ThreadScope {
            first: cx.vars.len(),
            lent: Vec::new(),
        });
    }

    /// Notes what a thread of the innermost scope uses from before the scope. `from` is
    /// where the log about the thread starts.
    pub(super) fn lend_to_thread<'a>(
        &mut self,
        n: &'a Node,
        around: &[Around],
        from: usize,
        cx: &mut Cx<'a>,
    ) {
        let own = from..cx.mark();
        let Some(first) = cx.scopes.last().map(|s| s.first) else {
            return;
        };
        let mut lent = Vec::new();
        for a in around {
            // A part of a list is one as long as the block goes on that lends it, and the thread
            // may start after that.
            let ty = cx.vars[a.var].ty.map(|t| cx.resolve(t));
            if a.var >= first && ty.is_some_and(|t| matches!(t.target(), Ty::Slice(..))) {
                let msg = "`{}` is a part of a list that is lent inside of the scope, and the thread can go on longer than that; let the thread work on a copy, `let {} = {}.to_vec();`, and give it back, or lend the part before the scope starts";
                let msg = msg.replace("{}", cx.vars[a.var].name);
                self.error(cx, "E0408", n, msg, None);
            }
            // The rounds of a loop inside of the scope, or the runs of a lambda in it.
            let in_loop = cx.loops.iter().find(|l| a.var < l.vars).map(|l| l.mark);
            let in_lambda = (cx.outside > first && a.var < cx.outside).then_some(cx.lambda_mark);
            let mut one = Lending {
                var: a.var,
                path: a.path.clone(),
                changes: a.changes,
                by: n,
                own: own.clone(),
                repeats: in_lambda.or(in_loop),
                is_each: false,
            };
            // `for x in &mut list { s.spawn(|| { *x += 1; }); }`: the list is lent as well.
            if let Some(of) = cx.vars[a.var].of.filter(|_| a.var >= first) {
                let repeats = cx.loops.iter().find(|l| of < l.vars).map(|l| l.mark);
                lent.push(Lending {
                    var: of,
                    path: String::new(),
                    changes: a.changes,
                    by: n,
                    own: own.clone(),
                    repeats: in_lambda.or(repeats),
                    is_each: true,
                });
            }
            if a.var >= first {
                one.path.clear();
            }
            lent.push(one);
        }
        if let Some(scope) = cx.scopes.last_mut() {
            scope.lent.extend(lent);
        }
    }

    /// The thread that was lent something last has all it needs: what the log says from here
    /// on is about others.
    pub(super) fn thread_started(n: &Node, cx: &mut Cx<'_>) {
        let end = cx.mark();
        let Some(scope) = cx.scopes.last_mut() else {
            return;
        };
        for l in &mut scope.lent {
            if n.kids.iter().any(|k| std::ptr::eq(k, l.by)) {
                l.own.end = end;
            }
        }
    }

    /// The end of a scope: what one of its threads changes nobody else may use, and what one
    /// looks at nobody may change.
    pub(super) fn leave_scope(&mut self, cx: &mut Cx<'_>) {
        let Some(scope) = cx.scopes.pop() else {
            return;
        };
        let log = cx.logged(0..cx.mark());
        for l in &scope.lent {
            let since = l.repeats.unwrap_or(l.own.end);
            let is_other = |(i, a): (usize, &super::context::Access)| {
                i >= since
                    && !l.own.contains(&i)
                    && a.var == l.var
                    && overlap(&a.path, &l.path)
                    && (a.write || l.changes)
            };
            let every = l.changes && l.repeats.is_some() && !l.is_each;
            let msg = match (every, log.iter().enumerate().any(is_other)) {
                (true, _) => "each of the threads that start here changes `{}`, and they run at the same time; keep it in a `Mutex` or an atomic number, or let each thread give back a part of the answer",
                (_, true) if l.changes => "this thread changes `{}`, and the scope uses it before the thread is over; use it after the scope, or keep it in a `Mutex`",
                (_, true) => "this thread looks at `{}`, and the scope changes it before the thread is over; change it after the scope, or keep it in a `Mutex`",
                _ => continue,
            };
            let msg = msg.replace("{}", cx.vars[l.var].name);
            let path = cx.path_of(l.by).unwrap_or_default();
            self.emit("E0404", msg, l.by.span, path, None);
        }
    }
}
