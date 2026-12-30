//! Whether a program has a map at all. `for (i, x) in y.enumerate()` is read as `for i, x in y`,
//! which says the same of a list, but of a map that `i` is a key. The parser does not know the
//! type of `y`, so where there can be a map the loop notes that it counts and the checker goes
//! by the type.

use crate::ast::{Kind, Node};
use crate::lexer::{Token, T};
use crate::names;
use crate::types::Ty;

/// What is read in another way where there are maps: loops that count, and the places of elements,
/// which are found by their positions in a list and by their keys in a map.
pub(super) const MATTERS_FOR: [&str; 2] = ["enumerate", "iter_mut"];

/// What gives a map without a type that says so: functions of the library, and the variant of
/// a value of JSON.
const GIVES: [&str; 7] = [
    "counts",
    "to_map",
    "to_btree_map",
    "new_map",
    "new_btree_map",
    "as_object",
    "Object",
];

/// One word too many does no harm: the loops are written out as they were, that is all.
fn is_word(word: &str) -> bool {
    let last = word.rsplit(['.', ':']).next().unwrap_or(word);
    word.contains("HashMap") || word.contains("BTreeMap") || GIVES.contains(&last)
}

/// Whether the words of a file say that there is one.
pub(super) fn says_map(toks: &[Token]) -> bool {
    toks.windows(2).any(|w| match &w[0].t {
        T::Ident(word) => is_word(word) || word == "map" && w[1].t == T::Lt,
        _ => false,
    })
}

/// Whether the text of another file can say so, found without reading it word by word.
pub(super) fn may_say_map(text: &str) -> bool {
    ["Map", "map<", "_map(", "counts(", "bject"]
        .iter()
        .any(|part| text.contains(part))
}

/// The same for an item that was read already. A loop that notes that it counts goes on doing
/// so, whatever became of the map.
pub(super) fn has_map(n: &Node) -> bool {
    let is_map = |t: Ty| matches!(t, Ty::Named("map" | "BTreeMap", _));
    let says_so = match n.kind {
        Kind::Type => n.ty.get().is_some_and(|t| t.any(&mut |t| is_map(t))),
        Kind::Call | Kind::Pattern => is_word(&n.val),
        Kind::ForEach => names::is_counted(&n.val),
        _ => false,
    };
    says_so || n.kids.iter().any(has_map)
}
