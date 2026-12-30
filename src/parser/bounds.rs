//! `map.range((Excluded(a), Included(b)))`: the ends of a part of a `BTreeMap` or a `BTreeSet`
//! where each says for itself whether it is among them.

use crate::ast::{Kind, Node};
use crate::defs::last_part;

use super::habits::looked_at;

/// An end of a range as it is written, with its key if it has one.
enum End {
    Included(Node),
    Excluded(Node),
    Unbounded,
}

/// Reads an end. `None` for something else, which may be a value that is an end only while the
/// program runs.
fn end_of(n: &Node) -> Option<End> {
    let kind = last_part(&n.val);
    if n.val != kind && !n.val.ends_with(&format!("Bound::{kind}")) {
        return None;
    }
    match (n.kind, kind, n.kids.as_slice()) {
        (Kind::Var, "Unbounded", _) => Some(End::Unbounded),
        (Kind::Call, "Included", [key]) => Some(End::Included(looked_at(key.clone()))),
        (Kind::Call, "Excluded", [key]) => Some(End::Excluded(looked_at(key.clone()))),
        _ => None,
    }
}
/// The function that gives the part of `args[0]` between the two ends in the tuple `args[1]`, and
/// its arguments.
pub(super) fn of(mut args: Vec<Node>) -> Result<(&'static str, Vec<Node>), Vec<Node>> {
    let is_pair = crate::types::is_tuple(&args[1].val) && args[1].kids.len() == 2;
    let parts = args[1].kids.iter().filter_map(|field| field.kids.first());
    let ends: Option<Vec<End>> = parts.map(end_of).collect();
    let (true, Some(ends)) = (is_pair, ends) else {
        return Err(args);
    };
    let mut ends = ends.into_iter();
    let (Some(from), Some(to)) = (ends.next(), ends.next()) else {
        return Err(args);
    };
    args.truncate(1);
    let (function, keys) = match (from, to) {
        (End::Unbounded, End::Unbounded) => (".range_all", vec![]),
        (End::Unbounded, End::Excluded(to)) => (".range_before", vec![to]),
        (End::Unbounded, End::Included(to)) => (".range_up_to", vec![to]),
        (End::Included(from), End::Unbounded) => (".range_from", vec![from]),
        (End::Included(from), End::Excluded(to)) => (".range_to", vec![from, to]),
        (End::Included(from), End::Included(to)) => (".range_through", vec![from, to]),
        (End::Excluded(from), End::Unbounded) => (".range_after", vec![from]),
        (End::Excluded(from), End::Excluded(to)) => (".range_between", vec![from, to]),
        (End::Excluded(from), End::Included(to)) => (".range_after_through", vec![from, to]),
    };
    args.extend(keys);
    Ok((function, args))
}
