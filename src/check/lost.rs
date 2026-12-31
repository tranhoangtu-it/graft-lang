//! What a program changes in a `Cell`, in a `RefCell` or behind a lock that lies in a copy of
//! something. Rust lends the elements of `list.iter().rev()` or `list.first()`, so what is
//! changed in them stays. Functions of the library hand on copies here, which nobody notices
//! unless something in them changes although they were only lent, and somebody looks at what they
//! were copied from, or at another copy, after that.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::ast::{binding, patterns, Kind, Node};
use crate::defs::{last_part, LIBRARY};
use crate::names;
use crate::types::Ty;

use super::context::Cx;
use super::Checker;

/// What stands for the maker of a copy that is no function.
const PART: &str = "[..]";
const LOOP: &str = "for";

/// A variable, by its place in `Walk::vars`, and the step at which it was looked at.
type Seen = (usize, usize);

/// The variable that stands for everything that others hold on to as well.
const LENT: usize = 0;

/// What is known about a variable.
#[derive(Default)]
struct Var<'n> {
    /// The step at which it is there.
    declared: usize,
    /// The step at which its value was there: for the variable of a loop, before the loop.
    made: usize,
    /// The variables whose values it leads to, or is a part of.
    from: Vec<Seen>,
    is_lent: bool,
    copied: Option<&'n str>,
    of: Vec<Seen>,
    lambda: Option<&'n Node>,
    /// The steps at which it is mentioned.
    seen: Vec<usize>,
    /// Those at which something in it is that can change.
    seen_cells: Vec<usize>,
}

/// What is known about the value of an expression.
#[derive(Clone, Default)]
struct Flow<'n> {
    /// The variables that it lies in.
    from: Vec<Seen>,
    /// The function that made a copy which it is, or has in itself.
    copied: Option<&'n str>,
    /// What was copied.
    of: Vec<Seen>,
}

impl<'n> Flow<'n> {
    fn lent(step: usize) -> Flow<'n> {
        Flow {
            from: vec![(LENT, step)],
            ..Flow::default()
        }
    }

    fn and(mut self, other: Flow<'n>) -> Flow<'n> {
        self.from.extend(other.from);
        self.copied = self.copied.or(other.copied);
        self.of.extend(other.of);
        self
    }

    /// A copy of this value, or of parts of it. One of a value that nobody else has is the
    /// value itself.
    fn copy(mut self, by: &'n str) -> Flow<'n> {
        if !self.from.is_empty() {
            self.copied = self.copied.or(Some(by));
            self.of.append(&mut self.from);
        }
        self
    }

    /// The value in a place of its own.
    fn own(mut self) -> Flow<'n> {
        self.from.clear();
        self
    }
}

/// Something that is changed in a copy: the call, what is copied and by which function.
struct Change<'n> {
    call: &'n Node,
    /// The function that makes the change.
    function: &'n str,
    ty: Ty,
    at: Flow<'n>,
    step: usize,
}

/// Follows the values of a function from where they are made to where they are changed. What the
/// checker found is noted in the tree.
struct Walk<'c, 's, 'n> {
    checker: &'c Checker<'s>,
    vars: Vec<Var<'n>>,
    /// The names in reach.
    names: Vec<(&'n str, usize)>,
    step: usize,
    /// The first and the last step of each loop and each lambda.
    rounds: Vec<(usize, usize)>,
    changes: Vec<Change<'n>>,
    /// The part of a variable that is mentioned at a step.
    paths: HashMap<usize, &'n str>,
    /// What the `break`s and `return`s around here give.
    given: Flow<'n>,
    known: RefCell<HashMap<(Ty, Option<&'n str>), bool>>,
    /// What is known about the lists that chains go through, for the functions further on that
    /// look at the elements where they are.
    gone_through: HashMap<*const Node, Flow<'n>>,
}

/// Whether a value of this type leads to the place of another one.
fn leads_on(ty: Ty) -> bool {
    ty.any(&mut |t| {
        matches!(t, Ty::Ref(..) | Ty::Slice(..) | Ty::Fn(..))
            || t.handle().is_some() && !t.is_fixed()
    })
}

/// Whether a type parameter is part of both types.
fn shares(a: Ty, b: Ty) -> bool {
    a.any(&mut |t| matches!(t, Ty::Param(_)) && b.any(&mut |u| t == u))
}

fn has_params(ty: Ty) -> bool {
    ty.any(&mut |t| matches!(t, Ty::Param(_)))
}

impl<'n> Walk<'_, '_, 'n> {
    /// Whether a value of this type has something in itself that changes although the value is
    /// only lent. What it shares with others, in an `Rc`, is not in a copy of it. Where the type
    /// is not known here, it can be any that has the function `changing`.
    fn has_cell(&self, ty: Ty, changing: Option<&'n str>) -> bool {
        if ty.is_scalar() || ty == Ty::String {
            return false;
        }
        if let Some(known) = self.known.borrow().get(&(ty, changing)) {
            return *known;
        }
        let has_one = self.finds_cell(ty, changing);
        self.known.borrow_mut().insert((ty, changing), has_one);
        has_one
    }

    fn finds_cell(&self, ty: Ty, changing: Option<&str>) -> bool {
        let sigs = self.checker.sigs;
        let mut seen: HashSet<&'static str> = HashSet::new();
        let mut is_asked = false;
        let mut pending = vec![ty];
        while let Some(t) = pending.pop() {
            match t {
                // An `error` does not change.
                Ty::Named("arc" | "weak" | "sender", _) | crate::traits::KEPT => {}
                t if t.is_fixed() => return true,
                Ty::Named(name, args) => {
                    pending.extend_from_slice(args);
                    if let Some(def) = sigs.type_def(name).filter(|_| seen.insert(name)) {
                        let slots = def.members.iter().flat_map(|m| &m.slots);
                        // What `T` stands for here is among the arguments.
                        pending.extend(slots.map(|s| sigs.filled(s.ty, &def.generics, args)));
                    }
                }
                Ty::Dyn(..) | Ty::Param(_) => {
                    let Some(function) = changing else {
                        return true;
                    };
                    // The answer is the same for every such type, and can have one in it again.
                    if std::mem::replace(&mut is_asked, true) {
                        continue;
                    }
                    let functions = sigs.with_name(function);
                    let owners = functions
                        .iter()
                        .filter_map(|f| sigs.function(f)?.params.first());
                    pending.extend(
                        owners
                            .map(|t| t.target())
                            .filter(|t| matches!(t, Ty::Named(..))),
                    );
                }
                Ty::Vec(t) | Ty::Arr(t, _) | Ty::Slice(t, _) | Ty::Ref(t, _) => pending.push(*t),
                _ => {}
            }
        }
        false
    }

    fn declare(&mut self, name: &'n str, flow: Flow<'n>, made: usize) -> usize {
        let id = self.vars.len();
        self.vars.push(Var {
            declared: self.step,
            made,
            from: flow.from,
            copied: flow.copied,
            of: flow.of,
            ..Var::default()
        });
        self.names.push((name, id));
        id
    }

    fn named(&self, name: &str) -> Option<usize> {
        let root = name.split('.').next()?;
        let mut known = self.names.iter().rev();
        known.find(|(n, _)| *n == root).map(|(_, id)| *id)
    }

    /// Looks at something that has names of its own. What is left of them outside is what
    /// their values came from.
    fn scoped(&mut self, inside: impl FnOnce(&mut Self) -> Flow<'n>) -> Flow<'n> {
        let (names, vars) = (self.names.len(), self.vars.len());
        let mut flow = inside(self);
        self.names.truncate(names);
        let mut pending = std::mem::take(&mut flow.from);
        while let Some((id, step)) = pending.pop() {
            match id < vars {
                true => flow.from.push((id, step)),
                false => pending.extend(&self.vars[id].from),
            }
        }
        flow
    }

    /// The same for something that can be done more than once.
    fn repeated(&mut self, inside: impl FnOnce(&mut Self) -> Flow<'n>) -> Flow<'n> {
        self.step += 1;
        let start = self.step;
        let flow = self.scoped(inside);
        self.rounds.push((start, self.step));
        flow
    }

    /// What more is put into a variable.
    fn put(&mut self, into: &Flow<'n>, more: Flow<'n>) {
        for (id, _) in &into.from {
            let var = &mut self.vars[*id];
            var.copied = var.copied.or(more.copied);
            var.of.extend(&more.of);
        }
    }

    fn value(&mut self, n: &'n Node) -> Flow<'n> {
        let flow = self.known_value(n);
        if let Some(noted) = self.gone_through.get_mut(&std::ptr::from_ref(n)) {
            *noted = flow.clone();
        }
        flow
    }

    fn known_value(&mut self, n: &'n Node) -> Flow<'n> {
        let flow = self.value_of(n);
        if let Some((Ty::Named("arc", _), _)) = n.ty.behind() {
            return Flow::lent(self.step);
        }
        match n.ty.get() {
            // What lies in an `Rc` is shared by all of its copies.
            Some(Ty::Named("arc", _)) => Flow::lent(self.step),
            Some(ty) if !self.has_cell(ty, None) => Flow::default(),
            Some(ty) if n.kind == Kind::Call && !leads_on(ty) => flow.own(),
            _ => flow,
        }
    }

    fn all(&mut self, kids: &'n [Node]) -> Flow<'n> {
        kids.iter()
            .fold(Flow::default(), |flow, k| flow.and(self.value(k)))
    }

    fn value_of(&mut self, n: &'n Node) -> Flow<'n> {
        match n.kind {
            Kind::Type => Flow::default(),
            Kind::Var => self.var(n),
            Kind::Index => {
                let of = self.value(&n.kids[0]);
                self.value(&n.kids[1]);
                match n.kids[1].kind {
                    // `list[1..]`
                    Kind::Range => of.copy(PART),
                    _ => of,
                }
            }
            Kind::Let | Kind::LetMut | Kind::LetTuple => self.let_value(n),
            Kind::Assign => {
                let flow = self.value(&n.kids[0]);
                if let Some(id) = self.named(&n.val) {
                    self.put(
                        &Flow {
                            from: vec![(id, 0)],
                            ..Flow::default()
                        },
                        flow,
                    );
                }
                Flow::default()
            }
            Kind::AssignIndex | Kind::AssignTuple => {
                let Some((value, places)) = n.kids.split_last() else {
                    return Flow::default();
                };
                let into = self.all(places);
                let flow = self.value(value);
                self.put(&into, flow);
                Flow::default()
            }
            Kind::If => {
                self.value(&n.kids[0]);
                self.all(&n.kids[1..])
            }
            Kind::Match => self.matched(n),
            Kind::Block => self.scoped(|w| {
                let Some((last, rest)) = n.kids.split_last() else {
                    return Flow::default();
                };
                w.all(rest);
                w.value(last)
            }),
            Kind::ForEach => self.loop_over(n),
            Kind::While | Kind::ForRange | Kind::ForThrough => {
                self.repeated(|w| {
                    for name in names::all(&n.val) {
                        w.declare(name, Flow::default(), w.step);
                    }
                    w.all(&n.kids)
                });
                Flow::default()
            }
            Kind::Loop => {
                let around = std::mem::take(&mut self.given);
                self.repeated(|w| w.all(&n.kids));
                std::mem::replace(&mut self.given, around)
            }
            Kind::Break | Kind::Return => {
                let flow = self.all(&n.kids);
                self.given = std::mem::take(&mut self.given).and(flow);
                Flow::default()
            }
            Kind::Lambda => self.lambda(n, |_| Flow::default()),
            Kind::Call => self.call(n),
            Kind::ExprStmt => {
                self.all(&n.kids);
                Flow::default()
            }
            _ => self.all(&n.kids),
        }
    }

    fn var(&mut self, n: &'n Node) -> Flow<'n> {
        self.step += 1;
        let Some(id) = self.named(&n.val) else {
            // A `static` is there for all.
            return Flow::lent(self.step);
        };
        let has_cell = n.ty.get().is_none_or(|ty| self.has_cell(ty, None));
        self.paths.insert(self.step, &n.val);
        let var = &mut self.vars[id];
        var.seen.push(self.step);
        if has_cell {
            var.seen_cells.push(self.step);
        }
        Flow {
            from: vec![(id, self.step)],
            copied: var.copied,
            of: var.of.clone(),
        }
    }

    fn let_value(&mut self, n: &'n Node) -> Flow<'n> {
        let Some(init) = n.kids.get(1) else {
            return Flow::default();
        };
        let mut flow = self.value(init);
        // What has a type without references is moved into the variable.
        if n.ty.get().is_some_and(|ty| !leads_on(ty)) {
            flow = flow.own();
        }
        for name in names::all(&n.val) {
            let id = self.declare(name, flow.clone(), self.step);
            self.vars[id].lambda = Some(init).filter(|init| init.kind == Kind::Lambda);
        }
        Flow::default()
    }

    fn matched(&mut self, n: &'n Node) -> Flow<'n> {
        let of = self.value(&n.kids[0]);
        let mut given = Flow::default();
        for arm in &n.kids[1..] {
            let flow = self.scoped(|w| {
                for pattern in patterns(arm) {
                    w.bound(pattern, &of);
                }
                w.all(&arm.kids[patterns(arm).len()..])
            });
            given = given.and(flow);
        }
        given
    }

    /// Declares the names that a pattern binds.
    fn bound(&mut self, pattern: &'n Node, of: &Flow<'n>) {
        if pattern.kind == Kind::Pattern && pattern.val == ".." {
            // The rest of a list is a list of its own.
            for bind in &pattern.kids {
                self.bound(bind, &of.clone().copy(PART));
            }
            return;
        }
        if pattern.kind == Kind::Bind || pattern.kids.is_empty() {
            for bind in binding(pattern) {
                for name in names::all(&bind.val) {
                    self.declare(name, of.clone(), self.step);
                }
            }
        }
        for k in &pattern.kids {
            self.bound(k, of);
        }
    }

    fn loop_over(&mut self, n: &'n Node) -> Flow<'n> {
        let mut items = self.value(&n.kids[0]);
        // Only a list is gone through in its place.
        let of = n.kids[0].ty.get().map(Ty::target);
        if let Some(Ty::Named("BinaryHeap" | "BTreeSet", _)) = of {
            items = items.copy(LOOP);
        }
        let made = self.step;
        self.repeated(|w| {
            for name in names::all(&n.val) {
                w.declare(name, items.clone(), made);
            }
            w.value(&n.kids[1])
        });
        Flow::default()
    }

    /// Goes through a lambda, whose parameters get what `handed` says. Returns what it gives.
    fn lambda(&mut self, n: &'n Node, handed: impl Fn(usize) -> Flow<'n>) -> Flow<'n> {
        let Some((body, binds)) = n.kids.split_last() else {
            return Flow::default();
        };
        let around = std::mem::take(&mut self.given);
        let made = self.step;
        let flow = self.repeated(|w| {
            for (i, bind) in binds.iter().enumerate() {
                for name in names::all(&bind.val) {
                    w.declare(name, handed(i), made);
                }
            }
            let last = w.value(body);
            std::mem::take(&mut w.given).and(last)
        });
        self.given = around;
        flow
    }

    fn call(&mut self, n: &'n Node) -> Flow<'n> {
        let full = match n.target.get() {
            Some(Ty::Named(full, _)) => full,
            _ => return self.call_of_value(n),
        };
        let checker = self.checker;
        let Some(sig) = checker.sigs.function(full) else {
            return self.all(&n.kids);
        };
        let by = last_part(full);
        let is_library = full.starts_with(LIBRARY);
        let lists = self.looked_at(n, is_library);
        let mut lent = None;
        let mut args: Vec<Flow<'n>> = Vec::with_capacity(n.kids.len());
        let mut kept: Vec<Flow<'n>> = Vec::new();
        for (i, k) in n.kids.iter().enumerate() {
            let param = sig.params.get(i).copied();
            let flow = match (k.kind, param) {
                (Kind::Lambda, Some(Ty::Fn(params, _))) if is_library => {
                    let handed: Vec<Flow<'n>> = params
                        .iter()
                        .map(|p| self.handed(*p, by, n, &sig.params, &args, lent.as_ref()))
                        .collect();
                    self.lambda(k, |j| handed.get(j).cloned().unwrap_or_default())
                }
                _ => self.value(k),
            };
            if i == 0 {
                lent = lists.as_deref().map(|all| self.noted(all));
            }
            // A list that takes something in, as with `refs.push(a)`.
            if let Some(Ty::Ref(_, true)) = sig.params.first().filter(|_| i > 0) {
                if flow.copied.is_some() {
                    kept.push(flow.clone());
                }
            }
            args.push(flow);
        }
        for more in kept {
            let into = args[0].clone();
            self.put(&into, more);
        }
        self.changed_by(n, full, &args);
        if !is_library {
            return self.given_by_own(by, sig.ret, &sig.params, args);
        }
        for (i, k) in n.kids.iter().enumerate() {
            if let (Kind::Var, Some(Ty::Fn(params, _))) = (k.kind, sig.params.get(i)) {
                let handed = params
                    .iter()
                    .map(|p| self.handed(*p, by, n, &sig.params, &args, lent.as_ref()));
                let handed: Vec<Flow<'n>> = handed.collect();
                self.changed_by_value(n, k, &handed);
            }
        }
        let gives_place = leads_on(sig.ret);
        let mut given = Flow::default();
        for (i, flow) in args.into_iter().enumerate() {
            let Some(param) = sig.params.get(i).copied() else {
                continue;
            };
            let is_part = match param {
                Ty::Fn(_, ret) => shares(*ret, sig.ret),
                param if has_params(sig.ret) => shares(param, sig.ret),
                _ => i == 0,
            };
            if !is_part {
                continue;
            }
            let is_copied = self.is_copied(param, n.kids.get(i)) || matches!(param, Ty::Fn(..));
            given = given.and(match gives_place || !is_copied {
                true => flow,
                false => flow.copy(by),
            });
        }
        // `list.windows(2)` gives most of the elements twice.
        if matches!(
            by,
            "windows" | "cycle" | "repeat" | "combinations" | "permutations"
        ) {
            given.of.push((LENT, self.step));
        }
        given
    }

    /// The lists whose elements a function of the library hands on where they are, if it does.
    fn looked_at(&mut self, n: &'n Node, is_library: bool) -> Option<Vec<&'n Node>> {
        // The elements of a deque are put into a list for this.
        let is_list = |of: &&Node| {
            let ty = of.ty.get();
            ty.is_none_or(|ty| ty.target().items().is_none())
        };
        let takes_function = || {
            n.kids
                .iter()
                .any(|k| matches!(k.ty.get(), Some(Ty::Fn(..))))
        };
        if !is_library || !takes_function() {
            return None;
        }
        let all = super::taken_over::lent_from(n, self.checker.sigs)?;
        if !all.iter().all(is_list) {
            return None;
        }
        let new = all
            .iter()
            .map(|l| (std::ptr::from_ref(*l), Flow::default()));
        self.gone_through.extend(new);
        Some(all)
    }

    /// What was found out about these lists.
    fn noted(&self, lists: &[&'n Node]) -> Flow<'n> {
        let noted = |list: &&Node| self.gone_through.get(&std::ptr::from_ref(*list));
        let flows = lists.iter().filter_map(noted).cloned();
        flows.fold(Flow::default(), Flow::and)
    }

    /// Whether a function of the library copies what it takes out of an argument.
    fn is_copied(&self, param: Ty, given: Option<&Node>) -> bool {
        match param {
            Ty::Ref(_, is_changed) | Ty::Slice(_, is_changed) => !is_changed,
            // A list becomes something that gives its elements one by one.
            Ty::Named("iter", _) => {
                let given = given.and_then(|k| k.ty.get());
                !matches!(given.map(Ty::target), Some(Ty::Named("iter", _)))
            }
            // `option.unwrap_or(&a)`
            _ => given.is_some_and(|k| k.kind == Kind::Ref),
        }
    }

    /// What a function of the library hands to a parameter of type `param` of a lambda. `lent` are
    /// the elements, if they are looked at where they are.
    fn handed(
        &self,
        param: Ty,
        by: &'n str,
        n: &'n Node,
        params: &[Ty],
        args: &[Flow<'n>],
        lent: Option<&Flow<'n>>,
    ) -> Flow<'n> {
        // The elements of a deque are put into a list for this.
        let is_list = |i: usize| {
            let given = n.kids.get(i).and_then(|k| k.ty.get());
            given.is_none_or(|ty| ty.target().items().is_none())
        };
        let is_place = matches!(param, Ty::Ref(..) | Ty::Slice(..));
        let mut handed = Flow::default();
        for (i, flow) in args.iter().enumerate() {
            let Some(of) = params.get(i).copied() else {
                continue;
            };
            let is_part = match has_params(param) {
                true => shares(param, of),
                false => i == 0,
            };
            if !is_part || matches!(of, Ty::Fn(..)) {
                continue;
            }
            if let Some(lent) = lent.filter(|_| i == 0) {
                handed = handed.and(match is_place {
                    true => lent.clone(),
                    false => lent.clone().copy(by),
                });
                continue;
            }
            let flow = flow.clone();
            handed = handed.and(
                match is_place && is_list(i) || !self.is_copied(of, n.kids.get(i)) {
                    true => flow,
                    false => flow.copy(by),
                },
            );
        }
        handed
    }

    /// What a function of the program returns.
    fn given_by_own(&self, by: &'n str, ret: Ty, params: &[Ty], args: Vec<Flow<'n>>) -> Flow<'n> {
        let gives_place = leads_on(ret);
        let hands_on = || self.checker.program.lent(self.checker.sigs).hands_on(by);
        let hands_on = !gives_place && hands_on();
        let mut given = Flow::default();
        for (flow, param) in args.into_iter().zip(params) {
            let is_lent = matches!(param, Ty::Ref(..) | Ty::Slice(..));
            if gives_place || !is_lent {
                given = given.and(flow);
            } else if hands_on {
                given = given.and(flow.copy(by));
            }
        }
        given
    }

    /// A call of a variable, of a variant or of something the compiler does itself.
    fn call_of_value(&mut self, n: &'n Node) -> Flow<'n> {
        let args: Vec<Flow<'n>> = n.kids.iter().map(|k| self.value(k)).collect();
        if !n.val.starts_with('.') && self.named(&n.val).is_some() {
            self.changed_by_value(n, n, &args);
        }
        args.into_iter().fold(Flow::default(), Flow::and)
    }

    /// Notes what a function that is a value, by the name in `called`, changes in what it gets.
    fn changed_by_value(&mut self, n: &'n Node, called: &'n Node, args: &[Flow<'n>]) {
        let known = self.named(&called.val);
        let lambda = known.and_then(|id| self.vars[id].lambda);
        let changing = last_part(&called.val);
        let lent = self.checker.program.lent(self.checker.sigs);
        let changes = |i: usize| match (known, lambda) {
            (_, Some(lambda)) => lent.is_changed_in(lambda, i),
            (Some(_), None) => lent.unknown_changes(),
            (None, None) => lent.changes(changing, i, args.len()),
        };
        for (i, flow) in args.iter().enumerate() {
            let ty = match called.kind {
                Kind::Call => called.kids.get(i).and_then(|k| k.ty.get()),
                _ => match called.ty.get() {
                    Some(Ty::Fn(params, _)) => params.get(i).copied(),
                    _ => None,
                },
            };
            let Some(ty) = ty.filter(|_| flow.copied.is_some() && changes(i)) else {
                continue;
            };
            if self.has_cell(ty, None) {
                self.changes.push(Change {
                    call: n,
                    function: changing,
                    ty: ty.target(),
                    at: flow.clone(),
                    step: self.step,
                });
            }
        }
    }

    /// Notes the call itself, if it changes something in a copy that it gets.
    fn changed_by(&mut self, n: &'n Node, full: &'static str, args: &[Flow<'n>]) {
        let is_place = |flow: &Flow<'_>| flow.copied.is_some() || !flow.from.is_empty();
        if !args.iter().any(is_place) {
            return;
        }
        let function = last_part(full);
        let is_library = full.starts_with(LIBRARY);
        if is_library && !self.checker.changes_unseen(full, &[]) {
            return;
        }
        for (i, (k, flow)) in n.kids.iter().zip(args).enumerate() {
            let changes = match is_library {
                true => i == 0 || function == "swap",
                false => {
                    let program = self.checker.program;
                    program
                        .lent(self.checker.sigs)
                        .changes(function, i, args.len())
                }
            };
            let Some(ty) = k.ty.get().filter(|_| changes && is_place(flow)) else {
                continue;
            };
            if self.has_cell(ty, Some(function)) {
                self.changes.push(Change {
                    call: n,
                    function,
                    ty: ty.target(),
                    at: flow.clone(),
                    step: self.step,
                });
            }
        }
    }

    /// Whether somebody looks at a variable after a step, which may be in the next round of a
    /// loop that the variable is not declared in.
    fn is_seen_after(&self, id: usize, step: usize) -> bool {
        self.is_among_after(id, &self.vars[id].seen, step)
    }

    fn is_among_after(&self, id: usize, seen: &[usize], step: usize) -> bool {
        let var = &self.vars[id];
        let again = |(start, end): &(usize, usize)| {
            let holds = |at: usize| *start <= at && at <= *end;
            holds(step) && !holds(var.declared) && seen.iter().any(|s| holds(*s))
        };
        seen.iter().any(|s| *s > step) || self.rounds.iter().any(again)
    }

    /// Whether somebody sees the value of a variable, or what it is a part of, after a step.
    fn is_known_after(&self, (id, step): Seen, asked: &mut HashSet<usize>) -> bool {
        let var = &self.vars[id];
        if var.is_lent || self.is_seen_after(id, step) {
            return true;
        }
        let of = |(of, _): &Seen| asked.insert(*of) && self.is_known_after((*of, var.made), asked);
        var.from.clone().iter().any(of)
    }

    /// Whether something was copied out of the place that is changed, and the copy is looked at
    /// after that, where Rust shows the change.
    fn is_copied_before(&self, change: &Change<'n>) -> bool {
        let mut places: Vec<Seen> = Vec::new();
        let mut pending = change.at.from.clone();
        while let Some(place) = pending.pop() {
            if !places.contains(&place) {
                places.push(place);
                pending.extend(&self.vars[place.0].from);
            }
        }
        let overlap = |a: usize, b: usize| {
            let (Some(a), Some(b)) = (self.paths.get(&a), self.paths.get(&b)) else {
                return true;
            };
            let mut parts = a.split('.').zip(b.split('.'));
            parts.all(|(a, b)| a == b)
        };
        self.vars.iter().enumerate().any(|(id, var)| {
            let is_copy = |(of, at): &Seen| {
                let mut places = places.iter();
                *at < change.step && places.any(|(p, step)| p == of && overlap(*at, *step))
            };
            var.copied.is_some()
                && var.of.iter().any(is_copy)
                && self.is_among_after(id, &var.seen_cells, change.step)
        })
    }

    /// Whether it shows that what was changed is a copy.
    fn is_noticed(&self, change: &Change<'n>) -> bool {
        let at = &change.at;
        if at.copied.is_none() {
            return self.is_copied_before(change);
        }
        if at
            .of
            .iter()
            .any(|of| self.is_known_after(*of, &mut HashSet::new()))
        {
            return true;
        }
        // `let b = a.clone();`, where Rust has a reference to the same value.
        let mut held: HashSet<usize> = HashSet::new();
        let mut pending: Vec<usize> = at.from.iter().map(|(id, _)| *id).collect();
        while let Some(id) = pending.pop() {
            if held.insert(id) {
                pending.extend(self.vars[id].from.iter().map(|(id, _)| *id));
            }
        }
        self.vars.iter().enumerate().any(|(id, var)| {
            let is_copy = var.of.iter().any(|(of, _)| held.contains(of));
            is_copy && !held.contains(&id) && self.is_seen_after(id, change.step)
        })
    }
}

impl Checker<'_> {
    /// Reports what is changed in a copy of something that Rust lends.
    pub(super) fn changes_in_copies(&mut self, f: &Node, cx: &Cx<'_>) {
        if self.sigs.runtime {
            return;
        }
        let mut walk = Walk {
            checker: self,
            vars: vec![Var {
                is_lent: true,
                ..Var::default()
            }],
            names: Vec::new(),
            step: 0,
            rounds: Vec::new(),
            changes: Vec::new(),
            paths: HashMap::new(),
            given: Flow::default(),
            known: RefCell::default(),
            gone_through: HashMap::new(),
        };
        let params = self
            .sigs
            .function(&f.val)
            .map_or(&[][..], |sig| &sig.params);
        for (p, ty) in f.kids[0].kids.iter().zip(params) {
            let id = walk.declare(&p.val, Flow::default(), 0);
            walk.vars[id].is_lent = leads_on(*ty);
        }
        walk.value(&f.kids[3]);
        let noticed = walk.changes.iter().find(|change| walk.is_noticed(change));
        let Some(change) = noticed else {
            return;
        };
        let (n, ty, function) = (change.call, change.ty.name(), change.function);
        let Some(by) = change.at.copied else {
            let msg = format!(
                "`{function}` changes something in a `{ty}`, and what was taken from there before and is used after this is a copy, which stays as it was; take it again after the change, or keep the values in an `Rc`, as in `Vec<Rc<..>>`"
            );
            let path = cx.path_of(n).unwrap_or_default();
            self.emit("E0408", msg, n.span, path, None);
            return;
        };
        let how = match by {
            PART => "a part of a list".to_string(),
            LOOP => "what a loop takes out of a set".to_string(),
            by => format!("what `{by}` gives"),
        };
        let msg = format!(
            "`{function}` changes something in a `{ty}` that is only lent, and here it is a copy, as {how} is, so the change would be lost; keep the values in an `Rc`, as in `Vec<Rc<..>>`, or go over the list itself, `for x in &list`, or by an index, `list[i]`"
        );
        let path = cx.path_of(n).unwrap_or_default();
        self.emit("E0408", msg, n.span, path, None);
    }
}
