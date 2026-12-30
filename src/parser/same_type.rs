//! What a program writes for a type of Rust that is none of its own here. `str` and `String` are
//! one type, and so are `T`, `&T`, `Box<T>` and an `Rc<T>` that nobody can tell from a `T`.
//! Where both have a function for a trait, one is left out if they do the same.

use crate::ast::{Kind, Node};
use crate::lexer::SyntaxError;

/// What only makes a text of a text, or says how to get at the value.
const SAYS_NOTHING: [&str; 9] = [
    "clone",
    ".clone",
    ".to_string",
    "to_string",
    ".to_owned",
    ".into",
    ".as_str",
    ".as_ref",
    ".seen",
];

/// `self`, `self.clone()`, `**self`, `self.as_ref()`: the value itself for a type without a
/// difference between them.
fn plain(n: &Node) -> &Node {
    let is_mark = n.kind == Kind::Ref || n.kind == Kind::Unary && n.val == "*";
    let is_same = n.kind == Kind::Call && n.kids.len() == 1 && SAYS_NOTHING.contains(&&*n.val);
    match is_mark || is_same {
        true => plain(&n.kids[0]),
        false => n,
    }
}

fn is_self(n: &Node) -> bool {
    let n = plain(n);
    n.kind == Kind::Var && n.val == "self"
}

/// Whether two functions do the same if `self` is the same for both.
fn are_alike(a: &Node, b: &Node) -> bool {
    if is_self(a) || is_self(b) {
        return is_self(a) && is_self(b);
    }
    a.kind == b.kind
        && a.val == b.val
        && a.kids.len() == b.kids.len()
        && a.kids.iter().zip(&b.kids).all(|(a, b)| are_alike(a, b))
}

/// The one thing that a function does.
fn only(f: &Node) -> Option<&Node> {
    let [one] = f.kids.get(3)?.kids.as_slice() else {
        return None;
    };
    match one.kind {
        Kind::Return | Kind::ExprStmt => one.kids.first(),
        _ => Some(one),
    }
}

/// Whether a function only calls the one of the same name for what is behind `self`, with the
/// other arguments as they are.
pub(super) fn hands_on(f: &Node, name: &str) -> bool {
    let Some(call) = only(f).filter(|n| n.kind == Kind::Call) else {
        return false;
    };
    let own = call.val.trim_start_matches('.');
    let is_named = own == name || own.ends_with(&format!("::{name}"));
    let names = f.kids[0].kids.iter().skip(1).map(|p| p.val.as_str());
    let given = call.kids.iter().skip(1).map(|a| match a.kind {
        Kind::Var => a.val.as_str(),
        _ => "",
    });
    is_named && call.kids.first().is_some_and(is_self) && names.eq(given)
}

/// Leaves out a function for `str` beside one for `String` that does the same.
pub(super) fn one_for_texts(items: &mut Vec<Node>) {
    let is_of_text = |i: &Node| i.kind == Kind::Fn && i.val.starts_with("<string>::");
    if items.iter().filter(|i| is_of_text(i)).count() < 2 {
        return;
    }
    let mut at = 0;
    while at < items.len() {
        let item = &items[at];
        let last = crate::defs::last_part(&item.val);
        let first = (0..at).find(|b| is_of_text(item) && items[*b].val == item.val);
        let Some(before) = first else {
            at += 1;
            continue;
        };
        let (a, b) = (&items[before], &items[at]);
        let is_same = are_alike(&a.kids[3], &b.kids[3]) || hands_on(b, last);
        let leaves_first = hands_on(a, last);
        match (is_same, leaves_first) {
            (true, _) => drop(items.remove(at)),
            (false, true) => drop(items.remove(before)),
            _ => at += 1,
        }
    }
}

/// `impl Shape for Box<dyn Shape>` and `impl<T: Shape> Shape for Box<T>`: what is in the box has
/// the trait already, and stands for itself here. `wants` are all functions of the trait.
/// Whether the functions only hand on to it, or an error at one that does more.
pub(super) fn of_box(items: &[Node], wants: &[String]) -> Result<(), SyntaxError> {
    let other = items
        .iter()
        .find(|f| f.kind != Kind::Fn || !hands_on(f, &f.val));
    let missing = wants.iter().find(|w| !items.iter().any(|f| f.val == **w));
    let (at, msg) = match (other, missing, items.first()) {
        (Some(f), _, _) => (
            f,
            format!("a value in a `Box`, in an `Rc` or behind a `&` stands for itself here, and has `{0}` already; this `{0}` does something else than to call that, so it has to be written for a struct of its own, as in `struct Boxed(Box<dyn Shape>);`", f.val),
        ),
        (None, Some(name), Some(first)) => (
            first,
            format!("a value in a `Box`, in an `Rc` or behind a `&` stands for itself here, and has all functions of the trait; in Rust the one in the `Box` has the `{name}` of the trait instead: write one that hands on, as in `fn {name}(&self) {{ (**self).{name}() }}`"),
        ),
        _ => return Ok(()),
    };
    Err(SyntaxError {
        code: "E0009",
        msg,
        start: at.span.start,
        end: at.span.end,
    })
}
