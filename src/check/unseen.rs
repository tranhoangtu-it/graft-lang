//! What a function changes although its type does not say so: what is in a `Cell`, a `RefCell`
//! or behind a lock that was only lent to it. When a lambda of a chain does that, it shows how
//! often and in which order the lambdas are called.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::ast::{is_static, Kind, Node};
use crate::defs::{last_part, without_types, Signatures, LIBRARY};
use crate::types::{Ty, FIXED};

use super::context::Cx;
use super::lent::Lent;
use super::Checker;

/// The functions of such a type that change what is in it, or lend it to be changed.
const CHANGES: [&str; 11] = [
    "set",
    "replace",
    "take",
    "swap",
    "update",
    "borrow_mut",
    "try_borrow_mut",
    "lock",
    "try_lock",
    "write",
    "try_write",
];

/// The items of the program, which one of them can ask about.
pub(crate) struct Program<'p> {
    pub(super) items: &'p [Node],
    /// The names of its functions that change something so, once somebody asked.
    unseen: OnceLock<HashSet<String>>,
    /// Whether one of its types has something in it that changes although it is only lent.
    has_cells: OnceLock<bool>,
    has_statics: OnceLock<bool>,
    makes_cells: OnceLock<bool>,
    lent: OnceLock<Lent>,
    /// The names of its functions that ask how many owners something has, once somebody asked.
    counting: OnceLock<HashSet<String>>,
}

impl<'p> Program<'p> {
    pub(crate) fn of(items: &'p [Node]) -> Program<'p> {
        Program {
            items,
            unseen: OnceLock::new(),
            has_cells: OnceLock::new(),
            has_statics: OnceLock::new(),
            makes_cells: OnceLock::new(),
            lent: OnceLock::new(),
            counting: OnceLock::new(),
        }
    }

    /// Whether something in a value of this type can change although the value is only lent.
    /// Most programs have no such type, and then nobody has to look into the fields.
    fn can_change(&self, sigs: &Signatures, ty: Ty) -> bool {
        let looks_inside = || {
            *self.has_cells.get_or_init(|| {
                let members = sigs.types.values().flat_map(|def| &def.members);
                let mut slots = members.flat_map(|m| &m.slots);
                slots.any(|s| s.ty.any(&mut is_cell))
            })
        };
        ty.any(&mut is_cell) || looks_inside() && has_inside(sigs, ty)
    }

    /// What its functions do with what is lent to them, once somebody asked.
    pub(super) fn lent(&self, sigs: &Signatures) -> &Lent {
        self.lent.get_or_init(|| Lent::of(self.items, sigs))
    }

    /// Whether a value that changes although it is only lent is made anywhere.
    pub(super) fn makes_cells(&self) -> bool {
        fn makes(n: &Node) -> bool {
            let is_new = || {
                let made = n.val.strip_suffix("::new").unwrap_or_default();
                FIXED.contains(&made)
            };
            n.kind == Kind::Call && is_new() || n.kids.iter().any(makes)
        }
        *self
            .makes_cells
            .get_or_init(|| self.items.iter().any(makes))
    }

    fn has_statics(&self) -> bool {
        *self
            .has_statics
            .get_or_init(|| self.items.iter().any(is_static))
    }

    /// The names of the functions that change something so, themselves or by what they call.
    /// Which function a call means is known by its name alone here, so one more may count.
    fn unseen(&self, sigs: &Signatures) -> &HashSet<String> {
        self.unseen.get_or_init(|| {
            let functions = self.items.iter().filter(|f| f.kind == Kind::Fn);
            let is_lent = |f: &Node| {
                let sig = sigs.function(&f.val);
                sig.is_some_and(|s| s.params.iter().any(|p| self.can_change(sigs, *p)))
            };
            let functions: Vec<(&Node, bool)> = functions.map(|f| (f, is_lent(f))).collect();
            let is_kept = |f: &Node| {
                let sig = sigs.function(&f.val).filter(|_| is_static(f));
                sig.is_some_and(|s| self.can_change(sigs, s.ret))
            };
            let has_statics = functions.iter().any(|(f, _)| is_kept(f));
            if !has_statics && !functions.iter().any(|(_, is_lent)| *is_lent) {
                return HashSet::new();
            }
            let calls = functions.iter().map(|(f, is_lent)| {
                let mut called = Vec::new();
                let changes = calls_of(f, *is_lent, &mut called);
                (last_part(&f.val), changes, called)
            });
            with_callers(calls.collect())
        })
    }

    /// The names of the functions that ask how many owners a shared value has, themselves or by
    /// what they call.
    fn counting(&self) -> &HashSet<String> {
        self.counting.get_or_init(|| {
            let functions = self.items.iter().filter(|f| f.kind == Kind::Fn);
            let calls = functions.map(|f| {
                let mut called = Vec::new();
                calls_of(f, false, &mut called);
                (last_part(&f.val), called.contains(&COUNTS), called)
            });
            with_callers(calls.collect())
        })
    }
}

/// The function that tells how many owners a shared value has.
const COUNTS: &str = "strong_count";

/// The names of the functions that do something, as the `bool` says, and of all that call one of
/// them. With each function are the names of those it calls.
fn with_callers(calls: Vec<(&str, bool, Vec<&str>)>) -> HashSet<String> {
    let mut callers: HashMap<&str, Vec<&str>> = HashMap::new();
    for (name, _, called) in &calls {
        for c in called {
            callers.entry(c).or_default().push(name);
        }
    }
    let mut found: HashSet<&str> = HashSet::new();
    let mut pending: Vec<&str> = calls.iter().filter(|c| c.1).map(|c| c.0).collect();
    while let Some(name) = pending.pop() {
        if found.insert(name) {
            pending.extend(callers.remove(name).unwrap_or_default());
        }
    }
    found.into_iter().map(str::to_string).collect()
}

/// Whether it is a `Cell` or the like, or something that can have anything in it.
fn is_cell(ty: Ty) -> bool {
    matches!(ty, Ty::Dyn(..)) || ty.is_fixed()
}

/// Whether there is such a type in the fields of this one, or in theirs.
fn has_inside(sigs: &Signatures, ty: Ty) -> bool {
    let mut seen: HashSet<&'static str> = HashSet::new();
    let mut pending = vec![ty];
    while let Some(t) = pending.pop() {
        match t {
            t if is_cell(t) => return true,
            Ty::Named(name, args) => {
                pending.extend_from_slice(args);
                if let Some(def) = sigs.type_def(name).filter(|_| seen.insert(name)) {
                    pending.extend(def.members.iter().flat_map(|m| &m.slots).map(|s| s.ty));
                }
            }
            Ty::Vec(t) | Ty::Arr(t, _) | Ty::Slice(t, _) | Ty::Ref(t, _) => pending.push(*t),
            _ => {}
        }
    }
    false
}

/// Whether a value of this type is or has an owner of something that is shared, which a copy of
/// the value would be as well.
pub(super) fn has_shared(sigs: &Signatures, ty: Ty) -> bool {
    let mut seen: HashSet<&'static str> = HashSet::new();
    let mut pending = vec![ty];
    while let Some(t) = pending.pop() {
        match t {
            Ty::Named("arc", _) => return true,
            Ty::Named("weak", _) => {}
            Ty::Named(name, args) => {
                pending.extend_from_slice(args);
                if let Some(def) = sigs.type_def(name).filter(|_| seen.insert(name)) {
                    pending.extend(def.members.iter().flat_map(|m| &m.slots).map(|s| s.ty));
                }
            }
            Ty::Vec(t) | Ty::Arr(t, _) | Ty::Slice(t, _) | Ty::Ref(t, _) => pending.push(*t),
            _ => {}
        }
    }
    false
}

/// Puts the names of the functions that are called in `n` into `called`, and gives whether one
/// of them changes something that was lent to the function, or a `static`.
fn calls_of<'n>(n: &'n Node, is_lent: bool, called: &mut Vec<&'n str>) -> bool {
    fn root(n: &Node) -> &str {
        match n.kids.first() {
            Some(first) if n.kind != Kind::Var => root(first),
            _ => last_part(&n.val),
        }
    }
    let mut changes = false;
    let mut is_lent = is_lent;
    if n.kind == Kind::Call {
        let name = last_part(without_types(&n.val).0).trim_start_matches('.');
        let is_static = || root(n).starts_with(|c: char| c.is_ascii_uppercase());
        changes = CHANGES.contains(&name) && (is_lent || is_static());
        called.push(name);
        // `COUNT.with(|c| c.set(1))`: the lambda is lent what a `static` holds.
        if matches!(name, "with_local" | "with_borrow_mut") {
            changes |= name == "with_borrow_mut";
            is_lent = true;
        }
    }
    for k in &n.kids {
        changes |= calls_of(k, is_lent, called);
    }
    changes
}

impl Checker<'_> {
    /// Notes that the function `full`, which is called here, changes something that its type does
    /// not tell about.
    pub(super) fn note_unseen(&self, full: &str, params: &[Ty], cx: &mut Cx<'_>) {
        if !(cx.unseen && cx.has_unseen) && self.changes_unseen(full, params) {
            cx.unseen = true;
            cx.has_unseen = true;
        }
        cx.has_counts |= self.asks_owners(full, params);
    }

    /// Whether the function `full` asks how many owners something has that is lent to it.
    pub(super) fn asks_owners(&self, full: &str, params: &[Ty]) -> bool {
        let shares = |p: &Ty| matches!(p, Ty::Ref(..) | Ty::Slice(..)) && has_shared(self.sigs, *p);
        match full.strip_prefix(LIBRARY) {
            Some(function) => function == "::arc::strong_count",
            None => params.iter().any(shares) && self.program.counting().contains(last_part(full)),
        }
    }

    /// Whether the function `full` changes something that its type does not tell about.
    pub(super) fn changes_unseen(&self, full: &str, params: &[Ty]) -> bool {
        let name = last_part(full);
        match full
            .strip_prefix(LIBRARY)
            .and_then(|f| f.strip_prefix("::"))
        {
            Some(function) => {
                let of = function.split("::").next().unwrap_or_default();
                FIXED.contains(&of) && CHANGES.contains(&name)
                    || function == "once_lock::get_or_init"
            }
            None => {
                // `shape.draw()`: which type it is may not be known.
                let is_any = |t: Ty| matches!(t.target(), Ty::Param("Self"));
                let is_lent = |p: &Ty| is_any(*p) || self.program.can_change(self.sigs, *p);
                let may = params.iter().any(is_lent) || self.program.has_statics();
                may && self.program.unseen(self.sigs).contains(name)
            }
        }
    }
}
