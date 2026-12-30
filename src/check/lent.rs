//! What the functions of a program do with what is lent to them, as far as their texts tell: in
//! which parameters they change something that is in a `Cell` or behind a lock, and whether they
//! return a copy of a part of one, where Rust returns a reference to it. Functions are checked
//! side by side, so there may be no types noted in the body of another one.

use std::collections::{HashMap, HashSet};

use crate::ast::{Kind, Node};
use crate::defs::{last_part, without_types, Signatures, LIBRARY};
use crate::names;
use crate::types::Ty;

use super::context::bound_in;

/// The names of the parameters or variables that something may be a part of, a bit for each.
type Marks<'n> = HashMap<&'n str, u64>;

/// The bit of what is given to a lambda that is kept somewhere. More parameters than there are
/// other bits share the last one of those.
const OF_LAMBDA: u64 = 1 << 63;

/// Stands for the number of arguments where nobody knows it: the function is handed on.
const ANY: usize = 62;

pub(super) struct Lent {
    /// By the name of a function, how many parameters it has and in which it changes something.
    changed: HashMap<String, Vec<(usize, u64)>>,
    /// Whether a lambda or a function that is handed on changes what it gets.
    unknown: bool,
    /// The names of the functions that return a copy of a part of what was lent to them.
    handing: HashSet<String>,
    /// The names of all functions.
    own: HashSet<String>,
}

/// A call in the body of a function: the name, and what each argument is a part of.
struct Called<'n> {
    name: &'n str,
    args: Vec<u64>,
}

struct Facts<'n> {
    name: &'n str,
    params: usize,
    changed: u64,
    calls: Vec<Called<'n>>,
    /// The arguments of functions that nobody knows here.
    unknown: u64,
    /// The functions that are handed on as values.
    handed_on: Vec<&'n str>,
}

impl Facts<'_> {
    /// What it changes, by what is known about the functions that it calls.
    fn changes(&self, known: &dyn Fn(&str, usize) -> u64, unknown: bool) -> u64 {
        let mut marks = self.changed;
        if unknown {
            marks |= self.unknown;
        }
        for call in &self.calls {
            let of = known(call.name, call.args.len());
            let args = call.args.iter().enumerate();
            marks |= args.fold(0, |m, (i, a)| if of & bit(i) != 0 { m | a } else { m });
        }
        marks
    }
}

/// Where the values of the names in a body come from. Names that are declared more than once
/// count as one.
#[derive(Default)]
struct Origins<'n> {
    made: Vec<(&'n str, &'n Node)>,
    lambdas: Vec<(&'n str, &'n Node)>,
    /// The parameters of lambdas that others may call.
    kept: Vec<&'n str>,
}

fn root(name: &str) -> &str {
    name.split('.').next().unwrap_or(name)
}

fn called(n: &Node) -> &str {
    last_part(without_types(&n.val).0).trim_start_matches('.')
}

/// `|x| ..` or `&|x| ..`
fn as_lambda(n: &Node) -> Option<&Node> {
    match n.kind {
        Kind::Lambda => Some(n),
        Kind::Ref => as_lambda(&n.kids[0]),
        _ => None,
    }
}

fn given(lambda: &Node) -> impl Iterator<Item = &str> {
    let binds = lambda.kids.split_last().map_or(&[][..], |(_, binds)| binds);
    binds.iter().flat_map(|b| names::all(&b.val))
}

/// Whether a call changes what is in a `Cell` or the like, by its name and the number of its
/// arguments: `text.replace(a, b)` is none.
fn is_change(n: &Node) -> bool {
    let count = match called(n) {
        "set" | "replace" | "swap" | "update" => 2,
        "take" | "borrow_mut" | "try_borrow_mut" | "lock" | "try_lock" | "write" | "try_write" => 1,
        _ => return false,
    };
    n.kids.len() == count && (n.val.starts_with('.') || n.val.contains("::"))
}

impl<'n> Origins<'n> {
    fn gather(&mut self, n: &'n Node, own: &dyn Fn(&str) -> bool) {
        match n.kind {
            Kind::Let | Kind::LetMut | Kind::LetTuple => {
                if let Some(init) = n.kids.get(1) {
                    if let Some(lambda) = as_lambda(init) {
                        self.lambdas.push((names::variable(&n.val).0, lambda));
                    }
                    self.made.extend(names::all(&n.val).map(|v| (v, init)));
                }
            }
            Kind::Assign => self.made.push((root(&n.val), &n.kids[0])),
            Kind::ForEach => {
                let items = &n.kids[0];
                self.made.extend(names::all(&n.val).map(|v| (v, items)));
            }
            Kind::Match => {
                let of = &n.kids[0];
                let binds = n.kids[1..].iter().flat_map(bound_in);
                self.made.extend(binds.map(|v| (v, of)));
            }
            Kind::Call => {
                let lambdas: Vec<&Node> = n.kids.iter().filter_map(as_lambda).collect();
                let others = n.kids.iter().filter(|k| as_lambda(k).is_none());
                let is_of_library = n.val.starts_with('.') && !own(called(n));
                for lambda in lambdas {
                    if !is_of_library {
                        self.kept.extend(given(lambda));
                    }
                    for name in given(lambda) {
                        self.made.extend(others.clone().map(|k| (name, k)));
                    }
                }
                let puts = [
                    "push",
                    "push_back",
                    "push_front",
                    "insert",
                    "extend",
                    "append",
                ];
                if let Some((list, values)) = n.kids.split_first() {
                    let is_list = list.kind == Kind::Var && !list.val.contains('.');
                    if is_list && is_of_library && puts.contains(&called(n)) {
                        self.made.extend(values.iter().map(|v| (&*list.val, v)));
                    }
                }
            }
            _ => {}
        }
        for k in &n.kids {
            self.gather(k, own);
        }
    }

    /// Follows where values go until nothing new is found.
    fn follow(&self, marks: &mut Marks<'n>, of: &dyn Fn(&Node, &Marks<'n>) -> u64) {
        let mut goes_on = true;
        while goes_on {
            goes_on = false;
            for (name, from) in &self.made {
                let more = of(from, marks);
                let known = marks.entry(name).or_default();
                goes_on |= *known | more != *known;
                *known |= more;
            }
        }
    }
}

/// What an expression is, or is a part of.
fn marks_of(n: &Node, marks: &Marks<'_>, own: &dyn Fn(&str) -> bool) -> u64 {
    let of = |k: &Node| marks_of(k, marks, own);
    let all = |kids: &[Node]| {
        let kids = kids.iter().filter(|k| k.kind != Kind::Lambda);
        kids.fold(0, |m, k| m | of(k))
    };
    match n.kind {
        Kind::Var => marks.get(root(&n.val)).copied().unwrap_or_default(),
        Kind::Call if n.val.starts_with('.') && !own(called(n)) => all(&n.kids[..1]),
        Kind::Call | Kind::StructLit | Kind::ArrayLit | Kind::ArrayRepeat | Kind::FieldInit => {
            all(&n.kids)
        }
        Kind::Field | Kind::Index | Kind::Ref | Kind::Unary | Kind::Try | Kind::As => {
            of(&n.kids[0])
        }
        Kind::If | Kind::Match => all(&n.kids[1..]),
        Kind::Arm | Kind::Block | Kind::Labeled => n.kids.last().map_or(0, of),
        Kind::Loop => given_by_breaks(n, &of),
        _ => 0,
    }
}

fn given_by_breaks(n: &Node, of: &dyn Fn(&Node) -> u64) -> u64 {
    let here = match n.kind {
        Kind::Break => n.kids.first().map_or(0, of),
        _ => 0,
    };
    n.kids.iter().fold(here, |m, k| m | given_by_breaks(k, of))
}

fn bit(at: usize) -> u64 {
    1 << at.min(62)
}

/// Looks through a body with these parameters.
fn facts<'n>(
    name: &'n str,
    params: &'n [Node],
    body: &'n Node,
    own: &dyn Fn(&str) -> bool,
) -> Facts<'n> {
    let mut origins = Origins::default();
    origins.gather(body, own);
    // One that has a name may be handed on by it.
    let named = origins.lambdas.iter();
    let handed_on = named.filter(|(name, _)| mentions(body, name));
    origins.kept.extend(handed_on.flat_map(|(_, f)| given(f)));
    let mut marks = Marks::new();
    for (i, p) in params.iter().enumerate() {
        for name in names::all(&p.val) {
            *marks.entry(name).or_default() |= bit(i);
        }
    }
    for name in &origins.kept {
        *marks.entry(name).or_default() |= OF_LAMBDA;
    }
    if !origins.lambdas.is_empty() {
        let mut calls = Vec::new();
        calls_in(body, &mut calls);
        for call in calls {
            let lambda = origins.lambdas.iter().find(|(name, _)| *name == call.val);
            for name in lambda.into_iter().flat_map(|(_, lambda)| given(lambda)) {
                origins.made.extend(call.kids.iter().map(|k| (name, k)));
            }
        }
    }
    origins.follow(&mut marks, &|n, marks| marks_of(n, marks, own));
    let mut found = Facts {
        name,
        params: params.len(),
        changed: 0,
        calls: Vec::new(),
        unknown: 0,
        handed_on: Vec::new(),
    };
    let is_lambda = |name: &str| origins.lambdas.iter().any(|(known, _)| *known == name);
    let mut calls = Vec::new();
    calls_in(body, &mut calls);
    for n in calls {
        let args: Vec<u64> = n.kids.iter().map(|k| marks_of(k, &marks, own)).collect();
        let all = args.iter().fold(0, |m, a| m | a);
        let name = called(n);
        if is_change(n) {
            found.changed |= args[0];
            if name == "swap" {
                found.changed |= args[1];
            }
        }
        for k in n.kids.iter().filter(|k| k.kind == Kind::Var) {
            let name = last_part(&k.val);
            if own(name) && !marks.contains_key(&*k.val) {
                // `list.for_each(show)`, where it is known who calls it, or `each(&list, show)`.
                if !n.val.starts_with('.') || own(called(n)) {
                    found.handed_on.push(name);
                }
                let args = vec![all; ANY];
                found.calls.push(Called { name, args });
            }
        }
        if !n.val.starts_with('.') && marks.contains_key(root(&n.val)) {
            if !is_lambda(&n.val) {
                found.unknown |= all;
            }
        } else if own(name) {
            found.calls.push(Called { name, args });
        }
    }
    found
}

/// Whether a variable is used as a value, and not only called.
fn mentions(n: &Node, name: &str) -> bool {
    n.kind == Kind::Var && n.val == name || n.kids.iter().any(|k| mentions(k, name))
}

fn calls_in<'n>(n: &'n Node, found: &mut Vec<&'n Node>) {
    if n.kind == Kind::Call {
        found.push(n);
    }
    for k in &n.kids {
        calls_in(k, found);
    }
}

/// What says whether a function returns a part of what is lent to it.
struct Parts<'c> {
    sigs: &'c Signatures,
    /// The functions of the program by their own names.
    own: &'c HashMap<&'c str, Vec<&'c str>>,
    handing: HashSet<&'c str>,
}

impl Parts<'_> {
    /// Whether an expression is a copy of a part of what the names in `marks` stand for.
    fn is_part(&self, n: &Node, marks: &Marks<'_>) -> bool {
        let of = |k: &Node| self.is_part(k, marks);
        match n.kind {
            Kind::Var => marks.get(root(&n.val)).is_some_and(|m| *m != 0),
            Kind::Call => {
                let name = called(n);
                if self.hands_on(n, name) {
                    return n.kids.iter().any(of);
                }
                let is_wrap = matches!(&*n.val, "some" | "ok");
                let is_known = || !self.can_be_own(n, name) && !self.takes_out(name);
                (is_wrap || n.val.starts_with('.') && is_known()) && n.kids.first().is_some_and(of)
            }
            Kind::Field | Kind::Index | Kind::Ref | Kind::Unary | Kind::Try => of(&n.kids[0]),
            Kind::Block | Kind::Arm => n.kids.last().is_some_and(of),
            Kind::If | Kind::Match => n.kids[1..].iter().any(of),
            _ => false,
        }
    }

    /// A function of the program that returns a reference, or a copy where Rust returns one.
    fn hands_on(&self, n: &Node, name: &str) -> bool {
        let gives_place = |full: &&str| {
            let ret = self.sigs.function(full).map(|sig| sig.ret);
            ret.is_some_and(|ret| ret.any(&mut |t| matches!(t, Ty::Ref(..))))
        };
        self.can_be_own(n, name)
            && (self.handing.contains(name)
                || self
                    .own
                    .get(name)
                    .is_some_and(|f| f.iter().any(gives_place)))
    }

    /// `list.pop()` gives the element itself.
    fn takes_out(&self, name: &str) -> bool {
        let kinds = self.sigs.receivers(name).unwrap_or_default();
        kinds.iter().any(|kind| {
            let sig = self.sigs.function(&format!("{LIBRARY}::{kind}::{name}"));
            let first = sig.and_then(|sig| sig.params.first());
            matches!(first, Some(Ty::Ref(_, true) | Ty::Slice(_, true)))
        })
    }

    /// Whether a call of a function called `name` can mean one of the program, as far as the
    /// call itself tells.
    fn can_be_own(&self, n: &Node, name: &str) -> bool {
        let fits = |full: &&str| {
            let Some(sig) = self.sigs.function(full) else {
                return false;
            };
            let fits = |(k, p): (&Node, &Ty)| k.kind != Kind::Lambda || matches!(p, Ty::Fn(..));
            sig.params.len() == n.kids.len() && n.kids.iter().zip(&sig.params).all(fits)
        };
        self.own.get(name).is_some_and(|all| all.iter().any(fits))
    }

    fn returns_part(&self, n: &Node, marks: &Marks<'_>) -> bool {
        match n.kind {
            Kind::Lambda => false,
            Kind::Return => n.kids.first().is_some_and(|e| self.is_part(e, marks)),
            _ => n.kids.iter().any(|k| self.returns_part(k, marks)),
        }
    }
}

impl Lent {
    pub(super) fn of(items: &[Node], sigs: &Signatures) -> Lent {
        let functions: Vec<&Node> = items.iter().filter(|f| f.kind == Kind::Fn).collect();
        let mut own: HashMap<&str, Vec<&str>> = HashMap::new();
        for f in &functions {
            own.entry(last_part(&f.val)).or_default().push(&f.val);
        }
        let is_own = |name: &str| own.contains_key(name);
        let facts: Vec<Facts<'_>> = functions
            .iter()
            .map(|f| facts(last_part(&f.val), &f.kids[0].kids, &f.kids[3], &is_own))
            .collect();
        let mut changed: HashMap<String, Vec<(usize, u64)>> = HashMap::new();
        let mut unknown = false;
        let mut goes_on = true;
        while goes_on {
            goes_on = false;
            for f in &facts {
                let marks = f.changes(&|name, count| of(&changed, name, count), unknown);
                let hands_on = |name: &&str| changed.contains_key(*name);
                let is_unknown = marks & OF_LAMBDA != 0 || f.handed_on.iter().any(hands_on);
                goes_on |= is_unknown && !unknown;
                unknown |= is_unknown;
                let known = of(&changed, f.name, f.params);
                if known | marks != known {
                    goes_on = true;
                    let all = changed.entry(f.name.to_string()).or_default();
                    all.retain(|(count, _)| *count != f.params);
                    all.push((f.params, known | marks));
                }
            }
        }
        Lent {
            changed,
            unknown,
            handing: handing(&functions, &own, sigs),
            own: own.keys().map(|name| name.to_string()).collect(),
        }
    }

    /// Whether the function of the program with this name changes something in its parameter
    /// `at` of `count`.
    pub(super) fn changes(&self, name: &str, at: usize, count: usize) -> bool {
        of(&self.changed, name, count) & bit(at) != 0
    }

    /// Whether a function that nobody knows, such as a parameter `f: impl Fn(&T)`, may change
    /// something in what it gets.
    pub(super) fn unknown_changes(&self) -> bool {
        self.unknown
    }

    pub(super) fn hands_on(&self, name: &str) -> bool {
        self.handing.contains(name)
    }

    /// Whether a lambda changes something in its parameter t.
    pub(super) fn is_changed_in(&self, lambda: &Node, at: usize) -> bool {
        let Some((body, binds)) = lambda.kids.split_last() else {
            return false;
        };
        let is_own = |name: &str| self.own.contains(name);
        let facts = facts("", binds, body, &is_own);
        let known = |name: &str, count| of(&self.changed, name, count);
        facts.changes(&known, self.unknown) & bit(at) != 0
    }
}

/// The parameters in which the functions of this name and with so many parameters change
/// something.
fn of(changed: &HashMap<String, Vec<(usize, u64)>>, name: &str, count: usize) -> u64 {
    let all = changed.get(name).map_or(&[][..], |all| all);
    let fits = all.iter().filter(|(c, _)| *c == count || count == ANY);
    fits.fold(0, |m, (_, marks)| m | marks)
}

/// The functions that return a copy of something that is only lent to them, or of a part of
/// that, where Rust returns a reference: `self.items.iter().find(..)`.
fn handing(
    functions: &[&Node],
    own: &HashMap<&str, Vec<&str>>,
    sigs: &Signatures,
) -> HashSet<String> {
    let is_lent = |t: &Ty| matches!(t, Ty::Ref(..) | Ty::Slice(..));
    let is_value = |t: Ty| !t.is_scalar() && t != Ty::Unit && !t.any(&mut |t| is_lent(&t));
    let is_own = |name: &str| own.contains_key(name);
    let mut parts = Parts {
        sigs,
        own,
        handing: HashSet::new(),
    };
    let mut candidates = Vec::new();
    for f in functions {
        let Some(sig) = sigs.function(&f.val) else {
            continue;
        };
        if !is_value(sig.ret) || !sig.params.iter().any(is_lent) {
            continue;
        }
        let mut origins = Origins::default();
        origins.gather(&f.kids[3], &is_own);
        candidates.push((*f, sig, origins));
    }
    loop {
        let before = parts.handing.len();
        for (f, sig, origins) in &candidates {
            let name = last_part(&f.val);
            if parts.handing.contains(name) {
                continue;
            }
            let params = f.kids[0].kids.iter().zip(&sig.params);
            let lent = params.filter(|(_, t)| is_lent(t));
            let mut marks: Marks<'_> = lent.map(|(p, _)| (&*p.val, 1)).collect();
            origins.follow(&mut marks, &|n, marks| u64::from(parts.is_part(n, marks)));
            if parts.returns_part(&f.kids[3], &marks) {
                parts.handing.insert(name);
            }
        }
        if parts.handing.len() == before {
            break;
        }
    }
    parts.handing.iter().map(|name| name.to_string()).collect()
}
