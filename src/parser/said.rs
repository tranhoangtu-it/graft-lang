//! Types that Rust programs write where Graft needs none, since the value says what it is. Only
//! what is read from a text or converted from another number does not: there the type is kept, at
//! the lambda that makes the value.

use crate::ast::{Kind, Node};
use crate::types::Ty;

/// The name of the type that nobody wrote down, for part of another one.
const UNSAID: Ty = Ty::Named("_", &[]);

/// Whether a value is made in there by a call that leaves it to its place which type that is.
pub(super) fn reads(n: &Node) -> bool {
    n.kind == Kind::Call && matches!(n.val.as_str(), ".parse" | ".try_into")
        || n.kids.iter().any(reads)
}

/// The method that a function of a trait or of `str` is, called by its path: `str::parse(text)`.
pub(super) fn reader(path: &str) -> Option<&'static str> {
    let (owner, last) = path.rsplit_once("::")?;
    match (crate::defs::last_part(owner), last) {
        ("str", "parse") | ("FromStr", "from_str") => Some("parse"),
        ("TryInto", "try_into") | ("TryFrom", "try_from") => Some("try_into"),
        _ => None,
    }
}

/// Whether it is the name of a function that Rust has for the types of numbers themselves.
pub(super) fn belongs_to_numbers(name: &str) -> bool {
    let of_kinds = [
        "wrapping_",
        "checked_",
        "saturating_",
        "overflowing_",
        "from_",
    ];
    matches!(name, "from" | "try_from" | "pow")
        || of_kinds.iter().any(|part| name.starts_with(part))
}

fn is_number(ty: Ty) -> bool {
    ty.is_whole() || ty.has_point() || ty.is_wide()
}

/// What the block of a lambda is called by for the type written after its `->`: nothing unless
/// it says of what kind a number is. What is only lent is for the value to say.
pub(super) fn of_lambda(ty: Option<Ty>) -> String {
    let told = ty.map(|ty| {
        ty.map(&mut |t| match t {
            Ty::Ref(..) | Ty::Slice(..) | Ty::Fn(..) | Ty::Dyn(..) => Some(UNSAID),
            _ => None,
        })
    });
    let told = told.filter(|ty| ty.any(&mut |t| is_number(t)));
    told.map_or(String::new(), Ty::name)
}

/// The type of what a collection is made of, for which a list may hold options or results.
fn element(of: Ty) -> Option<Ty> {
    match of {
        Ty::Vec(t) => Some(*t),
        Ty::Named("set" | "BTreeSet" | "deque" | "BinaryHeap", [t]) => Some(*t),
        Ty::Named("map" | "BTreeMap", [key, value]) => Ty::tuple(&[*key, *value]),
        Ty::Named("result", [all, e]) => Some(Ty::with_args("result", &[element(*all)?, *e])),
        Ty::Named("option", [all]) => Some(Ty::with_args("option", &[element(*all)?])),
        _ => None,
    }
}

/// Whether it is a kind of number that a number as it is written does not have by itself.
fn is_short(ty: Ty) -> bool {
    is_number(ty) && !matches!(ty, Ty::I64 | Ty::F64)
}

/// The call `name` that makes a collection of a list, with the types of what is in there where
/// they are numbers that nothing else may give a kind: `(0..3).collect::<Vec<u8>>()`.
pub(super) fn making(name: &str, of: &[Ty]) -> String {
    let is_known =
        |ty: &Ty| !ty.any(&mut |t| t == UNSAID || matches!(t, Ty::Ref(..) | Ty::Slice(..)));
    if !of.iter().any(|ty| is_short(*ty)) || !of.iter().all(is_known) {
        return name.to_string();
    }
    let types: Vec<String> = of.iter().map(|ty| ty.name()).collect();
    format!("{name}::<{}>", types.join(", "))
}

/// `list.map(|s| s.parse().unwrap_or(0)).collect::<Vec<u8>>()`: the lambda gives a `u8`.
pub(super) fn collected(list: &mut Node, to: Ty) {
    const PASS_ON: [&str; 8] = [
        ".filter",
        ".take",
        ".skip",
        ".rev",
        ".take_while",
        ".skip_while",
        ".step_by",
        ".inspect",
    ];
    let mut at = list;
    while at.kind == Kind::Call && PASS_ON.contains(&at.val.as_str()) && !at.kids.is_empty() {
        at = &mut at.kids[0];
    }
    let ty = match at.val.as_str() {
        ".map" => element(to),
        ".filter_map" => element(to).map(|t| Ty::with_args("option", &[t])),
        _ => None,
    };
    let lambda = at.kids.get_mut(1).filter(|f| f.kind == Kind::Lambda);
    if let (Some(_), Some(body)) = (ty, lambda.and_then(|f| f.kids.last_mut())) {
        if body.val.is_empty() && (element(to).is_some_and(is_short) || reads(body)) {
            body.val = of_lambda(ty);
        }
    }
}

/// `Some::<u8>(text.parse().unwrap_or(0))`: the call with its types, or `None` where it has no
/// room for them.
pub(super) fn typed(mut call: Node, types: &[Ty]) -> Option<Node> {
    let takes = match call.val.as_str() {
        "some" | "max" | "min" => 1,
        "ok" | "err" => 2,
        said if said.contains("::<") => return Some(call),
        _ => return None,
    };
    if call.kind != Kind::Call || types.len() != takes {
        return None;
    }
    let types: Vec<String> = types.iter().map(|t| t.name()).collect();
    call.val = format!("{}::<{}>", call.val, types.join(", "));
    Some(call)
}

/// `[1, 2, 3].iter().sum::<u32>()`: whether the type has to be kept, since the numbers of the list
/// may have no kind but this one. They are of 64 bits by themselves.
pub(super) fn is_total(list: &Node, types: &[Ty]) -> bool {
    let is_usual = |t: Ty| matches!(t, Ty::I64 | Ty::F64);
    matches!(types, [t] if is_number(*t) && (!is_usual(*t) || reads(list)))
}
