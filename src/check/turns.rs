//! Whether the functions of a chain have to be called for one value after the other, as in
//! Rust, or may each make a whole list, which is the same where nobody can tell. The checker
//! refuses what has to go value by value and cannot, and lowering asks here as well, so the two
//! agree on every chain.

use crate::ast::{Kind, Node};
use crate::defs::{last_part, Signatures};
use crate::types::Ty;

use super::iterators::{chained, given_by};
use super::plain::{is_plain, seen, seen_when_called, Seen, Shows};
use super::taken_over::ends_one_by_one;

/// The functions that make a chain of another one.
const STEPS: [&str; 23] = [
    "map",
    "filter",
    "filter_map",
    "flat_map",
    "flatten",
    "flatten_some",
    "flatten_ok",
    "take",
    "skip",
    "take_while",
    "skip_while",
    "map_while",
    "step_by",
    "enumerate",
    "zip",
    "zip_from",
    "chain",
    "rev",
    "scan",
    "inspect",
    "peekable",
    "cycle",
    "by_ref",
];

/// Those that need not see all values, and those that do something for each.
const ENDS: [&str; 34] = [
    "find",
    "find_map",
    "position",
    "any",
    "all",
    "next",
    "first",
    "get",
    "fold",
    "for_each",
    "all_ok",
    "all_some",
    "try_fold",
    "try_fold_ok",
    "reduce",
    "partition",
    "count",
    "least",
    "greatest",
    "least_by_key",
    "greatest_by_key",
    "least_by",
    "greatest_by",
    "min",
    "max",
    "min_by_key",
    "max_by_key",
    "min_by",
    "max_by",
    "sum",
    "product",
    "sum_ok",
    "sum_some",
    "is_sorted",
];

/// More of them. The last three begin at the end.
const MORE_ENDS: [&str; 5] = [
    "product_ok",
    "product_some",
    "rposition",
    "rfind",
    "nth_back",
];

/// Which of all these may stop before the last value.
const CUTS: [&str; 24] = [
    "take",
    "take_while",
    "map_while",
    "scan",
    "zip",
    "find",
    "find_map",
    "position",
    "rposition",
    "any",
    "all",
    "next",
    "first",
    "get",
    "all_ok",
    "all_some",
    "try_fold",
    "try_fold_ok",
    "sum_ok",
    "sum_some",
    "product_ok",
    "product_some",
    "rfind",
    "nth_back",
];

/// Which of them give the values themselves again.
const PICKS: [&str; 9] = [
    "filter",
    "take",
    "skip",
    "take_while",
    "skip_while",
    "step_by",
    "enumerate",
    "zip",
    "chain",
];

/// Whose own work is done by the functions of the type of the values.
const BY_TYPE: [&str; 7] = [
    "sum",
    "product",
    "least",
    "greatest",
    "min",
    "max",
    "is_sorted",
];

/// Something in a chain that shows in which order its functions are called, and that this
/// cannot be done here as Rust does it.
#[derive(Clone, Copy)]
pub(crate) struct Wrong<'n> {
    /// The call that is in the way, and its name.
    pub(crate) at: &'n Node,
    pub(crate) function: &'n str,
    /// What would show.
    pub(crate) cause: Seen<'n>,
}

/// What is known about a chain up to one of its functions.
#[derive(Default)]
struct Order<'n> {
    /// What shows of the functions that are called for its values.
    marks: Vec<Seen<'n>>,
    /// Whether the order or the number of the calls shows.
    is_told: bool,
    wrong: Option<Wrong<'n>>,
    /// The chains that a function gives, which Rust does not go through before somebody asks.
    inner: Option<Seen<'n>>,
}

impl<'n> Order<'n> {
    fn has_more(&self) -> bool {
        self.marks.iter().any(|m| m.shows == Shows::More)
    }

    /// One more function that is called for the values.
    fn mark(&mut self, new: Seen<'n>) {
        if new.shows > Shows::Nothing {
            self.is_told |= !self.marks.is_empty() && (new.shows == Shows::More || self.has_more());
            self.marks.push(new);
        }
    }

    fn blame(&mut self, at: &'n Node, function: &'n str) {
        if let (None, Some(cause)) = (self.wrong, self.marks.first()) {
            self.wrong = Some(Wrong {
                at,
                function,
                cause: *cause,
            });
        }
    }
}

/// The name of a function for chains without the mark of one that gives the places of elements
/// which there is no copy of, see `one_owner.rs`.
pub(crate) fn without_seen(name: &str) -> &str {
    match name {
        "filter_seen" => "filter",
        "enumerate_seen" => "enumerate",
        "skip_seen" => "skip",
        "take_seen" => "take",
        "rev_seen" => "rev",
        _ => name,
    }
}

fn gives_places(n: &Node) -> bool {
    matches!(n.target.get(), Some(Ty::Named(full, _)) if full.ends_with("_seen"))
}

/// The name of a function of the library that goes through the values of a chain or a list.
pub(crate) fn in_chain(n: &Node) -> Option<&'static str> {
    let (Kind::Call, Some(Ty::Named(full, _))) = (n.kind, n.target.get()) else {
        return None;
    };
    let mut modules = ["std::vec::", "std::range::", "std::iter::"].into_iter();
    let name = without_seen(modules.find_map(|m| full.strip_prefix(m))?);
    let is_one = STEPS.contains(&name) || ENDS.contains(&name) || MORE_ENDS.contains(&name);
    // What is a range stays one: its numbers need no function.
    let is_range = n.ty.get().is_some_and(|ty| ty.target().is_range());
    (is_one && !n.kids.is_empty() && !is_range).then_some(name)
}

/// Whether a function makes a chain of another one, so that the order of its calls can show.
pub(super) fn is_step(full: &str) -> bool {
    full.starts_with("std::") && STEPS.contains(&without_seen(last_part(full)))
}

/// The node that a call of a function which says nothing is about.
pub(super) fn through(n: &Node) -> &Node {
    match (n.kind, n.target.get()) {
        (Kind::Call, Some(Ty::Named(super::SAME, _))) => through(&n.kids[0]),
        (Kind::Ref, _) => through(&n.kids[0]),
        _ => n,
    }
}

fn is_function(n: &Node) -> bool {
    n.kind == Kind::Lambda || matches!(n.ty.get().map(Ty::target), Some(Ty::Fn(..)))
}

fn called<'n>(f: &'n Node, sigs: &Signatures) -> Seen<'n> {
    seen_when_called(if f.kind == Kind::Ref { &f.kids[0] } else { f }, sigs)
}

/// What shows when a chain is made, before anybody asks it for a value.
fn when_made(n: &Node, sigs: &Signatures) -> Shows {
    let n = through(n);
    let Some(_) = in_chain(n) else {
        return seen(n, sigs).shows;
    };
    let given = n.kids[1..].iter().filter(|k| !is_function(k));
    let given = given.map(|k| when_made(k, sigs)).max();
    when_made(&n.kids[0], sigs).max(given.unwrap_or(Shows::Nothing))
}

/// The chain that a lambda gives, if it is one that nobody went through.
fn given_chain<'n>(f: &'n Node, sigs: &Signatures) -> Option<Seen<'n>> {
    let body = f.kids.last().filter(|_| f.kind == Kind::Lambda)?;
    let last = body.kids.last()?;
    let value = match last.kind {
        Kind::Return | Kind::ExprStmt => last.kids.first()?,
        _ => last,
    };
    let value = through(value);
    let is_step = in_chain(value).is_some_and(|f| STEPS.contains(&f));
    order(value, sigs)
        .marks
        .first()
        .copied()
        .filter(|_| is_step)
}

/// The chain that a function for `flat_map` ends in, if the order of the calls in it can show and
/// what the function does can be put in where its chain is called for.
pub(crate) fn nested<'n>(f: &'n Node, sigs: &Signatures) -> Option<&'n Node> {
    fn is_simple(n: &Node) -> bool {
        let leaves = matches!(
            n.kind,
            Kind::Return
                | Kind::Try
                | Kind::While
                | Kind::Loop
                | Kind::Labeled
                | Kind::ForRange
                | Kind::ForThrough
                | Kind::ForEach
        );
        n.kind == Kind::Lambda || !leaves && n.kids.iter().all(is_simple)
    }
    fn has_zip(n: &Node, sigs: &Signatures) -> bool {
        let n = through(n);
        let Some(function) = in_chain(n) else {
            return false;
        };
        let sides = if function == "chain" { 2 } else { 1 };
        function == "zip" && is_loud(&n.kids[0], sigs)
            || n.kids[..sides].iter().any(|k| has_zip(k, sigs))
    }
    given_chain(f, sigs)?;
    let (body, params) = f.kids.split_last()?;
    let (last, before) = body.kids.split_last()?;
    let value = match last.kind {
        Kind::Return | Kind::ExprStmt => last.kids.first()?,
        _ => last,
    };
    let tail = through(value);
    let owned = params.iter().any(|p| match p.ty.get() {
        Some(ty) => super::plain::has_end(ty, sigs),
        None => true,
    });
    let is_fine = params.len() == 1 && !owned && before.iter().all(is_simple) && is_simple(tail);
    (is_fine && !has_zip(tail, sigs)).then_some(tail)
}

/// What is known about a chain that is gone through at once.
fn order<'n>(n: &'n Node, sigs: &Signatures) -> Order<'n> {
    order_by(n, false, sigs)
}

/// The same for one that is asked for one value after the other if `by_one` says so.
fn order_by<'n>(n: &'n Node, by_one: bool, sigs: &Signatures) -> Order<'n> {
    let n = through(n);
    let Some(function) = in_chain(n) else {
        let is_chain = n.ty.get().is_some_and(|ty| chained(ty).is_some());
        let mut all = Order {
            is_told: is_chain,
            ..Order::default()
        };
        let is_source =
            matches!(n.target.get(), Some(Ty::Named(f, _)) if f.starts_with("std::iter::"));
        if n.kind == Kind::Call && is_source {
            for k in n.kids.iter().filter(|k| is_function(k)) {
                all.mark(called(k, sigs));
            }
        }
        return all;
    };
    let is_step = STEPS.contains(&function);
    let first_by_one = match is_step {
        true => by_one || !goes_on_at_once(function),
        false => by_one || ends_by_one(function),
    };
    // The sides of a `zip` are asked one by one either way.
    let mut all = order_by(&n.kids[0], first_by_one, sigs);
    let is_cut = CUTS.contains(&function);
    // A list of some of the values has copies of them, and a loop can look at them where they are.
    if PICKS.contains(&function) && !gives_places(n) {
        let elem = n.kids[0].ty.get().and_then(|t| t.target().element());
        let has_none = |t: Ty| sigs.without_copy(t).is_some() || sigs.has_object(t).is_some();
        all.is_told |= elem.is_some_and(has_none);
    }
    // What is given to the function is worked out when the chain is made.
    if !all.marks.is_empty() {
        for k in n.kids[1..].iter().filter(|k| !is_function(k)) {
            let made = when_made(k, sigs);
            all.is_told |= made == Shows::More || made == Shows::End && all.has_more();
        }
    }
    if let (true, Some(_)) = (is_cut || function == "rev", all.inner) {
        all.is_told = true;
        all.blame(n, function);
    }
    match function {
        "zip" | "chain" => {
            let other = order_by(&n.kids[1], first_by_one, sigs);
            let is_known = function == "chain" || counts(n, by_one, sigs).is_some();
            if !is_known && !all.marks.is_empty() {
                all.blame(n, function);
            }
            all.is_told |= other.is_told && !other.marks.is_empty();
            all.is_told |= is_cut && !(all.marks.is_empty() && other.marks.is_empty());
            other.marks.into_iter().for_each(|m| all.mark(m));
            all.wrong = all.wrong.or(other.wrong);
            all.inner = all.inner.or(other.inner);
        }
        "rev" | "rposition" | "rfind" | "nth_back" => {
            all.is_told |= all.has_more();
            let is_fine = function != "rposition" || is_counted(&n.kids[0]);
            if !all.marks.is_empty() && !(is_fine && can_turn(&n.kids[0], sigs)) {
                all.blame(n, function);
            }
        }
        "cycle" if !all.marks.is_empty() => {
            all.is_told |= all.has_more();
            all.blame(n, function);
        }
        _ => {}
    }
    all.is_told |= is_cut && !all.marks.is_empty();
    for f in n.kids[1..].iter().filter(|k| is_function(k)) {
        let new = called(f, sigs);
        if let (true, Some(_)) = (new.shows > Shows::Nothing, all.inner) {
            all.is_told = true;
            all.blame(n, function);
        }
        all.mark(new);
        if is_step && !(function == "flat_map" && nested(f, sigs).is_some()) {
            all.inner = all.inner.or_else(|| given_chain(f, sigs));
        }
    }
    if BY_TYPE.contains(&function) && !all.marks.is_empty() {
        let elem = n.kids[0].ty.get().and_then(|t| t.target().element());
        if elem.is_none_or(|t| !is_plain(t, sigs)) {
            all.mark(Seen {
                shows: Shows::More,
                by: n,
            });
        }
        all.is_told |= function == "is_sorted";
        if all.inner.is_some() {
            all.inner = None;
        }
    }
    all.is_told |= ends_one_by_one(n, sigs, &|n: &Node| n.ty.get());
    all
}

/// The function that a call for a list is, if all functions before it have to be called for one
/// value after the other.
pub(crate) fn in_turn(n: &Node, sigs: &Signatures) -> Option<&'static str> {
    // Only what is asked for its values is known here.
    let function = in_chain(n).filter(|f| *f != "peekable")?;
    order(n, sigs).is_told.then_some(function)
}

/// Whether what the functions of a chain do shows at all, as it does between the rounds of a
/// loop.
pub(crate) fn shows(n: &Node, sigs: &Signatures) -> bool {
    if !gives_values(n) {
        return false;
    }
    let all = order(n, sigs);
    all.is_told || !all.marks.is_empty()
}

/// Whether the values of a chain come out of a call, and not what is made of all of them.
fn gives_values(n: &Node) -> bool {
    in_chain(through(n)).is_some_and(|f| STEPS.contains(&f))
}

/// Whether the values of a chain have to be made one after the other.
pub(crate) fn come_in_turn(n: &Node, sigs: &Signatures) -> bool {
    gives_values(n) && order(n, sigs).is_told
}

/// Whether what shows comes from functions before a call for a list, so that it cannot be made
/// a list first.
pub(crate) fn is_loud(n: &Node, sigs: &Signatures) -> bool {
    !order(n, sigs).marks.is_empty()
}

/// The part of a chain that `len` is asked of: Rust knows how many values there are without
/// calling the functions of a `map`.
pub(crate) fn counted(n: &Node) -> &Node {
    let n = through(n);
    match in_chain(n) {
        Some("map" | "enumerate" | "rev" | "inspect") => counted(&n.kids[0]),
        _ => n,
    }
}

/// Whether it is known how many values there are before a function is called.
fn is_counted(n: &Node) -> bool {
    let n = through(n);
    match in_chain(n) {
        Some("map" | "enumerate" | "rev" | "inspect" | "take" | "skip") => is_counted(&n.kids[0]),
        Some(_) => false,
        None => n.ty.get().is_some_and(|ty| chained(ty).is_none()),
    }
}

/// Whether the values can be asked for from the last one on.
fn can_turn(n: &Node, sigs: &Signatures) -> bool {
    let n = through(n);
    if !is_loud(n, sigs) {
        return true;
    }
    match in_chain(n) {
        Some("map" | "filter" | "filter_map" | "flatten_some" | "flatten_ok" | "inspect") => {
            can_turn(&n.kids[0], sigs)
        }
        Some("enumerate" | "take" | "skip") => is_counted(&n.kids[0]) && can_turn(&n.kids[0], sigs),
        Some("chain") => n.kids[..2].iter().all(|k| can_turn(k, sigs)),
        Some("rev") => true,
        _ => false,
    }
}

/// What `zip` of Rust knows about one side. That decides what it does with a second side that is
/// shorter: it asks the first one for another value before it finds the end of the second, or it
/// looks how long both are and asks for so many only.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
    /// Every value can be reached by its position.
    Placed,
    /// It is known how many there are. That counts if all values are gone through at once.
    Counted,
    /// One or the other: by position or taken apart, which was not kept.
    Listed,
    /// Nothing is known before the end.
    Open,
    Endless,
    /// This depends on something that cannot be seen here.
    Unknown,
}

fn side(n: &Node, sigs: &Signatures) -> Side {
    let n = through(n);
    let at_most = |of: Side| of.max(Side::Counted);
    let of = |i: usize| side(&n.kids[i], sigs);
    match (n.kind, n.target.get()) {
        (Kind::ArrayLit | Kind::ArrayRepeat, _) => Side::Listed,
        (Kind::Range, _) => match n.val.as_str() {
            "a.." => Side::Endless,
            "a..b" if n.kids[0].kind != Kind::Char => Side::Placed,
            _ => Side::Counted,
        },
        (Kind::Call, Some(Ty::Named(full, _))) => match without_seen(last_part(full)) {
            "map" | "enumerate" | "skip" => of(0),
            "take" | "rev" | "step_by" | "peekable" => match of(0) {
                Side::Endless => Side::Counted,
                known => at_most(known),
            },
            "zip" | "zip_from" => match [
                of(0),
                n.kids.get(1).map_or(Side::Endless, |k| side(k, sigs)),
            ] {
                [Side::Endless, other] | [other, Side::Endless] => other,
                [a, b] => a.max(b),
            },
            "chain" => at_most(of(0).max(of(1))),
            "repeat" | "repeat_with" | "cycle" if full.starts_with("std::iter::") => Side::Endless,
            "filter" | "filter_map" | "flatten" | "flatten_some" | "flatten_ok" | "take_while"
            | "skip_while" | "map_while" | "scan" | "inspect" | "from_fn" | "successors"
            | "chars" | "char_indices" | "lines" | "words" | "split" => Side::Open,
            "chunks" | "windows" | "chunks_exact" | "bytes" => Side::Placed,
            "to_vec" => Side::Listed,
            "flat_map" => Side::Unknown,
            _ => by_type(n, sigs),
        },
        _ => by_type(n, sigs),
    }
}

/// A list, a set and the like are looked at and not taken apart, as far as can be told here.
fn by_type(n: &Node, sigs: &Signatures) -> Side {
    match n.ty.get().map(Ty::target) {
        Some(Ty::Vec(_) | Ty::Slice(..) | Ty::Arr(..)) => Side::Placed,
        Some(Ty::Named("deque", _)) => Side::Placed,
        Some(Ty::Named("BTreeMap" | "BTreeSet" | "range", _)) => Side::Counted,
        Some(ty) if given_by(sigs, ty).is_some() => Side::Open,
        _ => Side::Unknown,
    }
}

/// Whether a `zip` looks how long its sides are. `by_one` says that it is asked for one value
/// after the other, and not for all at once. `None` if that is not known.
fn counts(n: &Node, by_one: bool, sigs: &Signatures) -> Option<bool> {
    let [a, b] = [&n.kids[0], &n.kids[1]].map(|k| side(k, sigs));
    match a.max(b) {
        _ if b == Side::Endless => Some(false),
        Side::Placed => Some(true),
        Side::Counted => Some(!by_one),
        Side::Listed => (!by_one).then_some(true),
        Side::Open | Side::Endless => Some(false),
        Side::Unknown => (a.min(b) == Side::Open).then_some(false),
    }
}

/// Whether a function goes through all values of the chain before it in one go, if it is asked
/// to do that itself.
fn goes_on_at_once(function: &str) -> bool {
    matches!(
        function,
        "map"
            | "enumerate"
            | "filter"
            | "filter_map"
            | "inspect"
            | "skip"
            | "chain"
            | "flat_map"
            | "flatten"
            | "flatten_some"
            | "flatten_ok"
    )
}

/// The same for the last function of a chain: one that need not see all values asks for one
/// after the other.
fn ends_by_one(function: &str) -> bool {
    CUTS.contains(&function) || matches!(function, "is_sorted" | "rposition")
}

/// Whether the calls of `zip` in a chain look how long their sides are: the addresses of those
/// that do. `in_loop` is whether a loop goes through it.
pub(crate) fn counting(n: &Node, in_loop: bool, sigs: &Signatures) -> Vec<usize> {
    fn find(n: &Node, by_one: bool, sigs: &Signatures, found: &mut Vec<usize>) {
        let n = through(n);
        let Some(function) = in_chain(n) else {
            return;
        };
        let is_asked = by_one;
        let by_one = by_one || !goes_on_at_once(function);
        if function == "zip" {
            if is_loud(&n.kids[0], sigs) && counts(n, is_asked, sigs) == Some(true) {
                found.push(std::ptr::from_ref(n) as usize);
            }
            find(&n.kids[1], true, sigs, found);
        } else if function == "chain" {
            find(&n.kids[1], by_one, sigs, found);
        }
        find(&n.kids[0], by_one, sigs, found);
    }
    let mut found = Vec::new();
    let n = through(n);
    let (first, by_one) = match in_chain(n) {
        Some(f) if !STEPS.contains(&f) => (&n.kids[0], in_loop || ends_by_one(f)),
        _ => (n, in_loop),
    };
    find(first, by_one, sigs, &mut found);
    found
}

/// The first loop or chain below a node that goes through a list one value after the other while
/// a round of the loop or a function of the chain changes it, with the name of the variable.
/// `loops` are the loops that change something which stands in what they go through.
pub(super) fn disturbed<'n>(
    n: &'n Node,
    loops: &[(usize, String)],
    sigs: &Signatures,
) -> Option<(&'n Node, String)> {
    fn sources<'n>(n: &'n Node, found: &mut Vec<&'n str>) {
        let n = through(n);
        if let Some(function) = in_chain(n) {
            let sides = if matches!(function, "zip" | "chain") {
                2
            } else {
                1
            };
            return n.kids[..sides].iter().for_each(|k| sources(k, found));
        }
        match n.kind {
            Kind::Var => found.extend(n.val.split('.').next()),
            Kind::Field | Kind::Index => sources(&n.kids[0], found),
            _ => {}
        }
    }
    fn changed(n: &Node, found: &mut Vec<&'static str>) {
        if in_chain(through(n)).is_none() {
            return;
        }
        for k in &through(n).kids {
            match (k.kind, k.target.get()) {
                (Kind::Lambda, Some(Ty::Named(names, _))) => found.extend(names.split(' ')),
                _ => changed(k, found),
            }
        }
    }
    let here = match n.kind {
        Kind::ForEach => {
            let at = std::ptr::from_ref(n) as usize;
            let own = loops.iter().find(|(node, _)| *node == at);
            let own = own.filter(|_| shows(&n.kids[0], sigs));
            own.map(|(_, name)| name.clone())
        }
        _ => None,
    };
    let of_chain = |chain: &'n Node| {
        let (mut from, mut all) = (Vec::new(), Vec::new());
        sources(chain, &mut from);
        changed(chain, &mut all);
        let name = from.into_iter().find(|name| all.contains(name));
        name.filter(|_| order(chain, sigs).is_told)
            .map(str::to_string)
    };
    let here = here.or_else(|| of_chain(n).filter(|_| in_chain(n).is_some()));
    match here {
        Some(name) => Some((n, name)),
        None => n.kids.iter().find_map(|k| disturbed(k, loops, sigs)),
    }
}

/// The first chain below a node that shows an order which cannot be kept.
pub(crate) fn wrong<'n>(n: &'n Node, sigs: &Signatures) -> Option<Wrong<'n>> {
    let here = match (n.kind, n.target.get()) {
        (Kind::ForEach, _) if gives_values(&n.kids[0]) => {
            let all = order_by(&n.kids[0], true, sigs);
            // The chains that a function gives are gone through between the rounds, too.
            let inner = all.inner.map(|cause| Wrong {
                at: &n.kids[0],
                function: "flat_map",
                cause,
            });
            all.wrong.or(inner)
        }
        (Kind::Call, Some(Ty::Named("std::len", _))) if n.val == ".len" => {
            let rest = counted(&n.kids[0]);
            let all = order(rest, sigs);
            let is_open = matches!(side(rest, sigs), Side::Open | Side::Unknown);
            let cause = all.marks.first();
            let cause = cause.filter(|_| !is_open && gives_values(rest));
            cause.map(|cause| Wrong {
                at: n,
                function: "len",
                cause: *cause,
            })
        }
        (Kind::Call, Some(Ty::Named("std::cmp" | "std::partial_cmp", _))) => {
            let mut sides = n.kids.iter().map(|k| (k, order(k, sigs)));
            let loud = sides.find(|(k, all)| gives_values(k) && !all.marks.is_empty());
            loud.map(|(_, all)| Wrong {
                at: n,
                function: "cmp",
                cause: all.marks[0],
            })
        }
        // What is kept here is a list, while in Rust nothing is called before somebody asks.
        (Kind::Call, _) if in_chain(n) == Some("peekable") => {
            let all = order(&n.kids[0], sigs);
            let mut marks = all.marks.iter();
            let cause = marks.find(|m| m.shows == Shows::More);
            cause.map(|cause| Wrong {
                at: n,
                function: "peekable",
                cause: *cause,
            })
        }
        (Kind::Call, _) if in_chain(n).is_some() => {
            let all = order(n, sigs);
            all.wrong.filter(|_| all.is_told)
        }
        _ => None,
    };
    here.or_else(|| below(n, sigs))
}

/// The same for what is around and in the functions of a chain, but not for each part of it.
fn below<'n>(n: &'n Node, sigs: &Signatures) -> Option<Wrong<'n>> {
    let is_step = |k: &'n Node| in_chain(k).is_some();
    let mut kids = n.kids.iter();
    let first = match n.kind {
        Kind::Call if is_step(n) => kids.next(),
        Kind::ForEach if gives_values(&n.kids[0]) => kids.next(),
        _ => None,
    };
    let first = first.map(through).and_then(|k| match is_step(k) {
        true => below(k, sigs),
        false => wrong(k, sigs),
    });
    first.or_else(|| kids.find_map(|k| wrong(k, sigs)))
}
