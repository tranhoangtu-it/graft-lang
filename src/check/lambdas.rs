//! Lambdas: functions written where they are handed over. One can look at the variables
//! around it and change them, which are lent to it for that call.

use std::collections::HashSet;

use crate::ast::{is_value, Kind, Node};
use crate::traits::FUNCTION;
use crate::types::Ty;

use super::binds::Source;
use super::context::{mentioned_after, Cx};
use super::types::Position;
use super::Checker;

/// The type argument in the note on a lambda that does something besides giving a value.
const ACTS: &[Ty] = &[Ty::Unit];

/// The same for a lambda that is kept, which has copies of what it uses.
const KEPT: &[Ty] = &[Ty::Bool];
const KEPT_AND_ACTS: &[Ty] = &[Ty::Unit, Ty::Bool];

/// The note on the name of such a lambda, given to a function. Nothing else has this name.
const NAMED: &str = "a lambda that acts";

/// Whether the argument is a lambda that does something besides giving a value, or the name of
/// one.
pub(crate) fn acts(n: &Node) -> bool {
    match (n.kind, n.target.get()) {
        (Kind::Lambda, Some(Ty::Named(_, [Ty::Unit, ..]))) => true,
        (Kind::Var, Some(Ty::Named(name, _))) => name == NAMED,
        _ => false,
    }
}

/// Whether a lambda is kept beyond the function it stands in.
pub(crate) fn is_kept(n: &Node) -> bool {
    n.kind == Kind::Lambda && matches!(n.target.get(), Some(Ty::Named(_, [.., Ty::Bool])))
}

/// Whether a lambda changes something from around it.
fn has_state(n: &Node) -> bool {
    matches!(n.target.get(), Some(Ty::Named(name, _)) if !name.is_empty())
}

/// A variable around a lambda that it uses.
pub(super) struct Around {
    pub(super) var: usize,
    /// The fields after it: only that part is used.
    pub(super) path: String,
    pub(super) changes: bool,
}

impl Checker<'_> {
    /// `|a, b| value` where a value of type `want` is called for.
    pub(super) fn lambda<'a>(
        &mut self,
        n: &'a Node,
        want: Option<Ty>,
        cx: &mut Cx<'a>,
    ) -> Option<Ty> {
        let is_lent = std::mem::take(&mut cx.lends);
        let in_scope = std::mem::take(&mut cx.in_scope);
        let (_, binds) = n.kids.split_last()?;
        let want = want.map(|t| cx.resolve(t));
        let want = want.map(|t| self.as_function(t, cx).unwrap_or(t));
        // One that runs only once can be kept, and owns what it uses.
        let once = want.and_then(Ty::called_once);
        let expected = match once.or(want) {
            Some(Ty::Fn(params, ret)) => {
                if params.len() != binds.len() {
                    let msg = format!(
                        "this function gets {} value(s), and the lambda names {}",
                        params.len(),
                        binds.len()
                    );
                    self.error(cx, "E0202", n, msg, None);
                    return None;
                }
                Some((params, *ret))
            }
            _ => None,
        };
        let ret = expected.map_or_else(|| cx.fresh(), |(_, ret)| ret);
        // `|s: &str| -> u8 { .. }`
        let written = n.kids.last().filter(|body| !body.val.is_empty());
        let written = written.and_then(|body| Ty::parse(&body.val));
        let written = written.map(|ty| {
            let ty = self.sigs.resolve_type(ty, cx.module, &cx.generics);
            ty.map(&mut |t| matches!(t, Ty::Named("_", _)).then(|| cx.fresh()))
        });
        let ret = written.filter(|ty| cx.unify(ret, *ty)).unwrap_or(ret);
        let first = cx.vars.len();
        let (scope, held) = (cx.scope.len(), cx.held.len());
        let (notes, along) = match once {
            Some(_) => self.taken_along(n, in_scope, cx),
            None => Default::default(),
        };
        let is_scope = matches!(expected, Some(([Ty::Ref(Ty::Named("scope", _), _)], _)));
        if is_scope {
            Self::enter_scope(cx);
        }
        let outside = std::mem::replace(&mut cx.outside, first);
        let loops = std::mem::take(&mut cx.loops);
        let outer_ret = std::mem::replace(&mut cx.ret, ret);
        let flow = cx.flow.clone();
        let acts = std::mem::take(&mut cx.acts);
        let unseen = std::mem::take(&mut cx.unseen);
        let mark = cx.mark();
        let since = cx.lent.len();
        let params = std::mem::replace(&mut cx.params, 0);
        let lambda_mark = std::mem::replace(&mut cx.lambda_mark, mark);
        let mut types = Vec::with_capacity(binds.len());
        for i in 0..binds.len() {
            let given = expected.map(|(params, _)| params[i]);
            let ty = self.child(n, i, cx, |c, b, cx| c.lambda_param(b, given, cx));
            types.push(ty.unwrap_or_else(|| cx.fresh()));
        }
        cx.params = cx.vars.len() - first;
        let is_expected = expected.is_some();
        self.child(n, binds.len(), cx, |c, b, cx| {
            c.lambda_body(b, ret, is_expected, cx);
        });
        if super::lending::has_place(cx.resolve(ret)) {
            self.outlive_the_call(n, since, cx);
        }
        // What is in a parameter comes from the argument.
        let around: Vec<(usize, String, bool)> = cx
            .lent
            .drain(since..)
            .filter(|(v, ..)| *v < first)
            .collect();
        cx.lent.extend(around);
        cx.params = params;
        cx.scope.truncate(scope);
        cx.held.truncate(held);
        cx.outside = outside;
        cx.loops = loops;
        cx.ret = outer_ret;
        cx.flow = flow;
        cx.lambda_mark = lambda_mark;
        if is_scope {
            self.leave_scope(cx);
        }
        if n.val == "move" && self.sigs.has_destructors() {
            self.goes_with_lambda(n, once.is_some(), cx);
        }
        let around = Self::used_around(first, mark, cx);
        for a in &around {
            cx.note_use(a.var, &a.path);
        }
        let is_chain = |a: &&Around| {
            let ty = cx.vars[a.var].ty.map(|ty| cx.resolve(ty));
            ty.is_some_and(|ty| super::chained(ty).is_some())
        };
        if let Some(name) = around.iter().find(is_chain).map(|a| cx.vars[a.var].name) {
            let msg = format!(
                "`{name}` gives its values one by one, which it does in the function it was made in and not in a lambda; give a value a name before it, `let x = {name}.next();`, or count in a variable: `let mut next = 0;`"
            );
            self.error(cx, "E0801", n, msg, None);
        }
        let at = std::ptr::from_ref(n) as usize;
        for a in around.iter().filter(|a| a.changes) {
            let place = cx.named(a.var, &a.path);
            cx.changed_by.push((at, place));
        }
        // Lowering keeps what a lambda changes where both find it.
        let changed: HashSet<&str> = around
            .iter()
            .filter(|a| a.changes)
            .map(|a| cx.vars[a.var].name)
            .collect();
        let changed: Vec<&str> = changed.into_iter().collect();
        if once.is_some() {
            let changed = changed.iter().map(|name| format!("!{name}"));
            let notes: Vec<String> = notes.into_iter().chain(changed).collect();
            cx.note_target(n, &notes.join(" "), &along);
            self.lend_to_thread(n, &around, mark, cx);
            cx.acts |= acts;
            cx.unseen |= unseen;
            cx.looks_around = false;
            let types: Vec<Ty> = types.iter().map(|t| cx.resolve(*t)).collect();
            let function = Ty::Fn(Ty::leak_all(&types), cx.resolve(ret).leak());
            return Some(Ty::with_args("once", &[function]));
        }
        let is_acting = cx.acts || cx.unseen || !changed.is_empty();
        let args = if is_acting { ACTS } else { &[] };
        let stays = cx.acts || !around.is_empty();
        // One that is kept gets copies of what it uses, so it may outlive the function.
        let is_kept = stays && !is_lent && self.can_be_kept(n, &around, cx);
        let args = match (is_kept, is_acting) {
            (true, true) => KEPT_AND_ACTS,
            (true, false) => KEPT,
            _ => args,
        };
        cx.note_target(n, &changed.join(" "), args);
        if n.val == "move" && !is_kept {
            self.no_copy_changes(n, &changed, cx);
        }
        cx.acts |= acts;
        cx.unseen |= unseen;
        cx.looks_around = stays && !is_kept;
        if stays && !is_lent && !is_kept {
            let name = |a: &Around| cx.vars[a.var].name;
            let changed = around.iter().find(|a| a.changes);
            let msg = match (changed, around.first()) {
                (Some(a), _) => format!(
                    "this lambda changes `{}`, which others see as well, so it cannot be kept; with `move` it changes a copy of its own, and an `Rc<RefCell<_>>` is shared",
                    name(a)
                ),
                (_, Some(a)) => format!(
                    "this lambda uses `{}` from around it, which there can be no copy of, so it can only be called, by a variable or by a function that does not keep it",
                    name(a)
                ),
                _ => "this lambda has effects, so it can only be called, by a variable or by a function that does not keep it".to_string(),
            };
            self.error(cx, "E0408", n, msg, None);
        }
        let types: Vec<Ty> = types.iter().map(|t| cx.resolve(*t)).collect();
        Some(Ty::Fn(Ty::leak_all(&types), cx.resolve(ret).leak()))
    }

    /// Whether a lambda can be returned or put somewhere with copies of what it uses. What it
    /// changes is its own only with a `move`; without it others would have to see the change.
    fn can_be_kept(&self, n: &Node, around: &[Around], cx: &Cx<'_>) -> bool {
        around.iter().all(|a| {
            let var = &cx.vars[a.var];
            let ty = var.ty.map(|t| cx.resolve(t));
            let is_changed = a.changes && (n.val != "move" || matches!(ty, Some(Ty::Ref(..))));
            let has_copy = ty.is_some_and(|t| {
                let is_own = n.val == "move" && !matches!(t, Ty::Ref(..));
                let t = match t.target() {
                    // It is gone for the function around the lambda, so a copy is as good.
                    Ty::Named("refcell" | "cell", [inner]) if is_own => *inner,
                    t => t,
                };
                let is_function = matches!(t, Ty::Fn(..));
                let has_object = !is_function && t.any(&mut |t| matches!(t, Ty::Dyn(..)));
                // Nobody counts who has the lambda, so the owner in it stays for good.
                let is_missed = match self.sigs.has_owners(t) {
                    Some(Ty::Named("sender", _)) => true,
                    Some(_) => self.counts_owners(),
                    None => false,
                };
                self.sigs.without_copy(t).is_none() && !has_object && !is_missed
            });
            !is_changed && has_copy && !cx.closures.contains(&a.var)
        })
    }

    /// Whether the program asks somewhere how many owners a value has, or does something only
    /// for the last one.
    fn counts_owners(&self) -> bool {
        fn asks(n: &Node) -> bool {
            let last = n.val.rsplit(['.', ':']).next().unwrap_or(&n.val);
            let is_one = matches!(
                last,
                "strong_count" | "weak_count" | "try_unwrap" | "into_inner" | "upgrade"
            );
            n.kind == Kind::Call && is_one || n.kids.iter().any(asks)
        }
        self.program.items.iter().any(asks)
    }

    /// The lambda that a variable was declared with.
    pub(super) fn written_lambda<'a>(name: &str, cx: &Cx<'a>) -> Option<&'a Node> {
        let init = cx.vars[cx.lookup(name)?].decl?.kids.get(1)?;
        (init.kind == Kind::Lambda).then_some(init)
    }

    /// Whether nothing but the value of a call of this variable can matter. One that was kept
    /// somewhere, or that a function gets, may do more.
    pub(super) fn only_gives(name: &str, cx: &Cx<'_>) -> bool {
        Self::written_lambda(name, cx).is_some_and(|l| !acts(l))
    }

    /// Notes on an argument that it is the name of a lambda that acts.
    pub(super) fn note_named<'a>(n: &'a Node, cx: &mut Cx<'a>) {
        if n.kind == Kind::Var && Self::written_lambda(&n.val, cx).is_some_and(acts) {
            cx.note_target(n, NAMED, &[]);
        }
    }

    /// Reports a copy of a lambda with a state of its own, which here would be the same one.
    pub(super) fn no_copy_of_state(&mut self, n: &Node, cx: &Cx<'_>) -> Option<()> {
        let of = match n.kind {
            Kind::Ref => &n.kids[0],
            _ => n,
        };
        if of.kind != Kind::Var || !Self::written_lambda(&of.val, cx).is_some_and(has_state) {
            return Some(());
        }
        let msg = format!(
            "`{}` changes something, and a copy of it would change the same; write the lambda a second time, or let a function return it",
            of.val
        );
        self.error(cx, "E0408", n, msg, None);
        None
    }

    /// Whether an expression names a lambda with a state of its own, which `&mut` hands on.
    pub(super) fn goes_on(n: &Node, cx: &Cx<'_>) -> bool {
        n.kind == Kind::Var
            && Self::written_lambda(&n.val, cx).is_some_and(|l| l.val == "move" && has_state(l))
    }

    /// Reports a lambda with a state of its own that is handed over by its value and used again.
    /// In Rust each of them would begin with the same state.
    pub(super) fn no_second_state(&mut self, call: &Node, a: &Node, cx: &Cx<'_>) {
        if !Self::goes_on(a, cx) {
            return;
        }
        let is_repeated = cx
            .lookup(&a.val)
            .is_some_and(|v| cx.loops.iter().any(|l| v < l.vars));
        let is_again = || is_repeated || mentioned_after(cx.f, a, &a.val);
        if is_again() {
            let msg = format!(
                "`{0}` changes something of its own, and `{1}` would get a copy of it that begins where this one stands; hand it on with `&mut {0}` to go on with the same one, or write the lambda a second time",
                a.val, call.val
            );
            self.error(cx, "E0408", a, msg, None);
        }
    }

    /// Reports a `move` lambda that changes a number which is used afterwards: in Rust that
    /// changes a copy, and here there is none.
    fn no_copy_changes(&mut self, n: &Node, changed: &[&str], cx: &mut Cx<'_>) {
        for name in changed {
            let ty = cx.lookup(name).and_then(|v| cx.vars[v].ty);
            let is_plain = ty.map(|t| cx.resolve(t)).is_some_and(|t| {
                !matches!(t, Ty::Ref(..) | Ty::Slice(..)) && !self.sigs.is_owned(t)
            });
            if is_plain && mentioned_after(cx.f, n, name) {
                let msg = format!(
                    "a `move` lambda would change a copy of `{name}` and leave the one that is used later; without `move` it changes `{name}` itself, and `let mut own = {name};` before it makes a copy to change"
                );
                self.error(cx, "E0408", n, msg, None);
            }
        }
    }

    /// The variables from before `first` that were used since `mark`.
    pub(super) fn used_around(first: usize, mark: usize, cx: &Cx<'_>) -> Vec<Around> {
        let mut around: Vec<Around> = Vec::new();
        for seen in cx.logged(mark..cx.mark()) {
            if seen.var >= first {
                continue;
            }
            let known = |a: &&mut Around| a.var == seen.var && a.path == seen.path;
            match around.iter_mut().find(known) {
                Some(a) => a.changes |= seen.write,
                None => around.push(Around {
                    var: seen.var,
                    path: seen.path,
                    changes: seen.write,
                }),
            }
        }
        around
    }

    /// Declares the variables of a parameter, which gets a value of type `given` if that
    /// is known.
    fn lambda_param<'a>(&mut self, b: &'a Node, given: Option<Ty>, cx: &mut Cx<'a>) -> Option<Ty> {
        let written = match b.kids.first() {
            Some(_) => Some(self.child(b, 0, cx, |c, t, cx| {
                c.check_type(t, Position::Parameter, cx)
            })?),
            None => None,
        };
        let ty = match (written, given) {
            (Some(written), Some(given)) => {
                // Whether it is lent is not for the lambda to say.
                if !cx.unify(written.target(), given.target()) {
                    let msg = format!(
                        "this gets a `{}`, not a `{}`",
                        cx.resolve(given).name(),
                        written.name()
                    );
                    self.error(cx, "E0201", b, msg, None);
                }
                given
            }
            (Some(ty), None) | (None, Some(ty)) => ty,
            (None, None) => cx.fresh(),
        };
        let ty = cx.resolve(ty);
        cx.note(b, ty);
        let source = Source {
            mutable: false,
            decl: None,
            lender: None,
        };
        cx.note_object(Some(ty));
        self.bind(&b.val, Some(ty), b, source, cx);
        Some(cx.resolve(ty))
    }

    fn lambda_body<'a>(&mut self, body: &'a Node, ret: Ty, is_expected: bool, cx: &mut Cx<'a>) {
        let ends_in_value = |b: &Node| {
            let last = b.kids.last();
            last.is_some_and(|s| is_value(s) || matches!(s.kind, Kind::If | Kind::Match))
        };
        match cx.resolve(ret) {
            Ty::Unit => self.block(body, cx),
            // An `if` without `else` at the end is a statement.
            Ty::Infer(_) if !ends_in_value(body) || ends_in_statement(body) => {
                self.block(body, cx);
                // One that nobody expects anything of and that never gets to its end gives
                // nothing either.
                let is_open = matches!(cx.resolve(ret), Ty::Infer(_));
                let ends = cx.flow.reachable || is_open && !is_expected;
                if ends && !cx.unify(ret, Ty::Unit) {
                    let msg = "some ways through this lambda give a value, and this one none";
                    self.error(cx, "E0208", body, msg.to_string(), None);
                }
                if is_open && !ends {
                    let never = cx.fresh_never();
                    cx.unify(ret, never);
                }
            }
            _ => self.block_with(body, Some(ret), cx),
        }
    }

    /// The lambdas among the arguments of a call that the function could keep, going by its
    /// signature: it would have to return them, or put them into something it was lent.
    pub(super) fn kept_lambdas(&self, n: &Node, params: &[Ty], ret: Ty, cx: &Cx<'_>) -> Vec<usize> {
        let mut lambdas = (0..n.kids.len()).filter(|i| cx.is_lambda(&n.kids[*i]));
        let Some(first) = lambdas.next() else {
            return Vec::new();
        };
        let takes_in = |p: &Ty| match p {
            Ty::Ref(t, true) | Ty::Slice(t, true) => self.has_function(**t),
            _ => false,
        };
        let keeps = self.has_function(ret) || params.iter().any(takes_in);
        let is_plain = |i: &usize| matches!(params.get(*i), Some(Ty::Fn(..)));
        std::iter::once(first)
            .chain(lambdas)
            .filter(|i| keeps || !is_plain(i))
            .collect()
    }

    /// The type of the functions that have the trait `of`, as with
    /// `impl<F: Fn(&str) -> bool> Rule for F`.
    pub(super) fn as_function(&self, of: Ty, cx: &mut Cx<'_>) -> Option<Ty> {
        if !matches!(of, Ty::Dyn(..)) || !self.sigs.has_functions_for(of) {
            return None;
        }
        let (_, method) = self.sigs.dispatched(of).into_iter().next()?;
        let key = format!("{FUNCTION}::{}", method.name);
        let full = self.sigs.impls.get(&key)?.first()?;
        let sig = self.sigs.function(full)?;
        let args: Vec<Ty> = sig.generics.iter().map(|_| cx.fresh()).collect();
        Some(sig.params.first()?.target().subst(&sig.generics, &args))
    }

    /// Whether a value of this type has a function in it.
    pub(super) fn has_function(&self, ty: Ty) -> bool {
        let mut seen: HashSet<&'static str> = HashSet::new();
        let mut pending = vec![ty];
        while let Some(t) = pending.pop() {
            let found = t.any(&mut |part| match part {
                Ty::Fn(..) => true,
                // Of any type that has the trait, so perhaps of one with a function in it.
                Ty::Dyn(..) if self.sigs.has_functions_for(part) => true,
                Ty::Dyn(..) => {
                    let mut types = self.sigs.types.values().flat_map(|def| &def.members);
                    types.any(|m| m.slots.iter().any(|s| has_plain(s.ty)))
                }
                Ty::Named(name, _) if seen.insert(name) => {
                    if let Some(def) = self.sigs.type_def(name) {
                        pending.extend(def.members.iter().flat_map(|m| &m.slots).map(|s| s.ty));
                    }
                    false
                }
                _ => false,
            });
            if found {
                return true;
            }
        }
        false
    }
}

/// Whether a function is written into a type.
fn has_plain(ty: Ty) -> bool {
    ty.any(&mut |t| matches!(t, Ty::Fn(..)))
}

/// Whether the block ends in an `if` or a `match` that has no value.
fn ends_in_statement(body: &Node) -> bool {
    body.kids.last().is_some_and(is_statement)
}

fn is_statement(n: &Node) -> bool {
    // A branch that ends in a jump goes along with the others.
    let has_none = |b: &Node| match b.kids.last() {
        Some(s) => is_statement(s) || !is_value(s) && !matches!(s.kind, Kind::If | Kind::Match),
        None => true,
    };
    match n.kind {
        Kind::If => n.kids.len() == 2 || n.kids[1..].iter().all(has_none),
        Kind::Match => n.kids[1..]
            .iter()
            .filter_map(|arm| arm.kids.last())
            .all(has_none),
        _ => false,
    }
}
