//! What Rust writes in another way and means the same. It is read as what it is called here,
//! so whoever knows Rust can write it down without a second thought. What means something
//! else here is left for the checker to explain.

use crate::ast::{Kind, Node};
use crate::lexer::T;
use crate::types::{Ty, Whole, I128, LIBRARY_TYPES, U128};

use super::bounds;
use super::changes::{self, lent, place_of};
use super::elements;
use super::within;
use super::{Parser, R};

/// What Rust does to a value before or after a chain of calls. Here a list has those
/// functions itself, so `x.iter()` is read as `x`.
pub(super) const SAYS_NOTHING: [&str; 8] = [
    "iter",
    "into_iter",
    "copied",
    "cloned",
    "as_str",
    "as_slice",
    "as_ref",
    "as_deref",
];

/// Functions that are read as something else, so that a program cannot have its own.
pub(super) fn is_taken(function: &str) -> bool {
    matches!(function, "iter_mut" | "collect" | "into")
}

/// Whether a program can have its own function of this name, although it says nothing for the
/// values of the library.
pub(super) fn is_own_too(function: &str) -> bool {
    SAYS_NOTHING.contains(&function) && !matches!(function, "iter" | "into_iter")
}

/// Whether `let b = x.name();` leaves `x` where it is.
pub(super) fn only_looks(name: &str) -> bool {
    SAYS_NOTHING.contains(&name) && name != "into_iter"
}

/// Whether a function of an `Option` or a `Result` takes the value in it over.
pub(super) fn takes_out(function: &str) -> bool {
    matches!(
        function,
        "map"
            | "map_or"
            | "map_or_else"
            | "map_err"
            | "and_then"
            | "and"
            | "or"
            | "or_else"
            | "filter"
            | "zip"
            | "is_some_and"
            | "is_none_or"
            | "is_ok_and"
            | "ok"
            | "ok_or"
            | "ok_or_else"
            | "unwrap_or"
            | "unwrap_or_else"
    )
}

/// The names of the types of Rust that go by another one here.
pub(super) const TYPES: [&str; 7] = [
    "String", "Vec", "Option", "Result", "HashMap", "HashSet", "VecDeque",
];

/// The functions that give an element of a list. In Rust that is an `Option`, because there
/// may be none; here the ones on the right do that.
const OF_SOME: [(&str, usize, &str); 6] = [
    (".max", 1, ".greatest"),
    (".min", 1, ".least"),
    (".max_by_key", 2, ".greatest_by_key"),
    (".min_by_key", 2, ".least_by_key"),
    (".max_by", 2, ".greatest_by"),
    (".min_by", 2, ".least_by"),
];

/// Whether it is the call of a function that gives one of the elements, if there is one.
pub(super) fn gives_one(n: &Node) -> bool {
    let gives = [
        "get",
        "first",
        "last",
        "find",
        "nth",
        "next",
        "next_back",
        "peek",
        "front",
        "back",
        "greatest",
        "least",
        "greatest_by_key",
        "least_by_key",
        "greatest_by",
        "least_by",
        "max",
        "min",
        "max_by_key",
        "min_by_key",
        "max_by",
        "min_by",
    ];
    let name = n.val.strip_prefix('.').filter(|_| n.kind == Kind::Call);
    name.is_some_and(|name| gives.contains(&name))
}

/// The function that gives an `option` where `n` is a call of one that gives the element.
fn of_some(n: &Node) -> Option<&'static str> {
    let known = OF_SOME
        .iter()
        .find(|(name, count, _)| n.val == *name && n.kids.len() == *count)?;
    (n.kind == Kind::Call).then_some(known.2)
}

/// Whether a method of this name gives an `Option` in Rust, and the element here.
pub(super) fn gives_option_in_rust(name: &str) -> bool {
    OF_SOME.iter().any(|(own, ..)| own[1..] == *name)
}

/// Whether it gives an element where Rust gives an `Option`.
pub(super) fn gives_element(n: &Node) -> bool {
    of_some(n).is_some()
}

/// The function that gives an `option`, as `name` does for an iterator in Rust.
pub(super) fn of_rust(name: &str, count: usize) -> &str {
    let known = OF_SOME.iter();
    let mut known = known.filter(|(of, n, _)| &of[1..] == name && *n == count);
    known.next().map_or(name, |(_, _, some)| &some[1..])
}

/// What a question that ends at the first answer is called for a variable that gives its
/// values one by one: the values up to the answer are taken from it.
pub(super) fn taking(name: &str, count: usize) -> &str {
    match (name, count) {
        ("any", 2) => "pop_any",
        ("all", 2) => "pop_all",
        ("find", 2) => "pop_find",
        ("position", 2) => "pop_position",
        ("find_map", 2) => "pop_find_map",
        ("nth", 2) => "pop_nth",
        _ => name,
    }
}

/// Whether a function goes through values up to the one that stops it, and leaves the rest.
pub(super) fn stops(name: &str) -> bool {
    matches!(name, "try_fold" | "try_for_each")
}

/// `.greatest().unwrap()` is `.max()`.
pub(super) fn without_option(n: &Node) -> Option<&'static str> {
    let mut known = OF_SOME.iter();
    let known = known.find(|(_, count, some)| n.val == *some && n.kids.len() == *count)?;
    (n.kind == Kind::Call).then_some(known.0)
}

/// The element itself where a call of an iterator of Rust gives an `Option` with it, for a
/// place that has no use for one, as in `v.iter().max() + 1`. An empty list ends the program.
pub(super) fn as_element(mut n: Node) -> Node {
    if let Some(name) = without_option(&n).filter(|_| !is_made(&n)) {
        n.val = name.to_string();
    }
    n
}

/// The sides of an operator: elements, unless both are an `Option`, which compare as well.
pub(super) fn sides(op: &str, lhs: Node, rhs: Node) -> Vec<Node> {
    let is_number = |n: &Node| matches!(n.kind, Kind::Int | Kind::Float | Kind::Char | Kind::Str);
    let both = without_option(&lhs).is_some() && without_option(&rhs).is_some();
    let takes_elements = match op {
        "==" | "!=" => is_number(&lhs) || is_number(&rhs),
        "&&" | "||" => false,
        _ => !both,
    };
    match takes_elements {
        true => vec![as_element(lhs), as_element(rhs)],
        false => vec![lhs, rhs],
    }
}

/// The value of a `match` or an `if let` that looks for `some`.
pub(super) fn as_option(mut n: Node) -> Node {
    if let Some(name) = of_some(&n) {
        n.val = name.to_string();
    }
    n
}

/// The same for one whose parts get names.
pub(super) fn as_matched(n: Node) -> Node {
    let mut n = as_option(n);
    // What is found in there is changed where it is.
    if n.kind == Kind::Call && n.val == ".as_mut" && is_place(&n.kids[0]) {
        return lent(n.kids.swap_remove(0));
    }
    n
}

/// A path without the parts of the library of Rust that say nothing about it.
fn short(name: &str) -> &str {
    const ROOTS: [&str; 3] = ["std::", "core::", "alloc::"];
    const MODULES: [&str; 14] = [
        "borrow::",
        "collections::",
        "str::",
        "slice::",
        "iter::",
        "string::",
        "vec::",
        "option::",
        "result::",
        "boxed::",
        "rc::",
        "sync::",
        "net::",
        "time::",
    ];
    let without = |name: &'_ str, parts: &[&str]| -> usize {
        parts
            .iter()
            .find(|p| name.starts_with(**p))
            .map_or(0, |p| p.len())
    };
    let inside = &name[without(name, &ROOTS)..];
    match inside.len() == name.len() {
        true => name,
        false => &inside[without(inside, &MODULES)..],
    }
}

/// The type with this name that a text is read as without a function of the program.
fn read_as(name: &str) -> Option<Ty> {
    whole(name).or_else(|| Ty::parse(name).filter(|t| t.is_scalar()))
}

/// Whether only the place of a value says what it becomes.
pub(super) fn is_into(n: &Node) -> bool {
    n.kind == Kind::Call && n.val == ".into"
}

/// The type of whole numbers with this name in Rust.
pub(super) fn whole(name: &str) -> Option<Ty> {
    match name {
        "i64" | "isize" => Some(Ty::I64),
        "usize" => Some(Ty::Int(Whole::U64)),
        "u128" => Some(U128),
        "i128" => Some(I128),
        name => Whole::of_name(name).map(Ty::Int),
    }
}

/// The function that does what `as name` does.
pub(super) fn converts_to(name: &str) -> Option<&'static str> {
    Some(match name {
        "i64" | "isize" => "to_i64",
        "u64" | "usize" => "to_u64",
        "u32" => "to_u32",
        "u16" => "to_u16",
        "u8" => "to_u8",
        "i32" => "to_i32",
        "i16" => "to_i16",
        "i8" => "to_i8",
        "f64" => "to_f64",
        "f32" => "to_f32",
        "char" => "to_char",
        "u128" => "to_u128",
        "i128" => "to_i128",
        "big" => "big",
        _ => return None,
    })
}

/// The type `name<args>` of Rust, if it is one that has another name here.
pub(super) fn type_of(name: &str, args: &[Ty]) -> Option<Ty> {
    let elem = |args: &[Ty]| Some(args.first()?.leak());
    Some(match (short(name), args) {
        ("String" | "str", []) => Ty::String,
        (name, []) if whole(name).is_some() => whole(name)?,

        ("io::Stdin" | "io::StdinLock" | "Stdin" | "StdinLock", _) => Ty::named("Stdin"),
        ("io::Stdout" | "io::StdoutLock" | "Stdout" | "StdoutLock", _) => Ty::named("Stdout"),
        ("io::BufReader" | "io::BufWriter" | "BufReader" | "BufWriter", [inner]) => *inner,
        ("Vec", [_]) => Ty::Vec(elem(args)?),
        ("Range" | "ops::Range" | "RangeInclusive" | "ops::RangeInclusive", [_]) => {
            Ty::with_args("range", args)
        }
        ("Option", [_]) => Ty::with_args("option", args),
        ("Result", [_, _]) => Ty::with_args("result", args),
        ("io::Result", [ok]) => Ty::with_args("result", &[*ok, Ty::named("io::Error")]),
        ("io::Error", []) => Ty::named("io::Error"),
        // What went wrong is told by a text here.
        ("serde_json::Result", [ok]) => Ty::with_args("result", &[*ok, Ty::String]),
        ("fmt::Result", []) => Ty::with_args("result", &[Ty::Unit, Ty::named("fmt::Error")]),
        ("fmt::Error", []) => Ty::named("fmt::Error"),
        ("serde_json::Error", []) => Ty::String,
        (
            name @ ("num::ParseIntError"
            | "num::ParseFloatError"
            | "num::TryFromIntError"
            | "num::IntErrorKind"
            | "ParseBoolError"
            | "char::ParseCharError"
            | "char::CharTryFromError"
            | "char::TryFromCharError"),
            [],
        ) => Ty::named(crate::defs::last_part(name)),
        ("HashMap", [_, _]) => Ty::with_args("map", args),
        ("DefaultHasher", []) => Ty::named("DefaultHasher"),
        ("HashSet", [_]) => Ty::with_args("set", args),
        ("BTreeMap", [_, _]) => Ty::with_args("BTreeMap", args),
        ("BTreeSet", [_]) => Ty::with_args("BTreeSet", args),
        ("VecDeque", [_]) => Ty::with_args("deque", args),
        // What gives one value after the other is a deque, of which the first is taken.
        ("Chars", []) => Ty::with_args("deque", &[Ty::Char]),
        ("CharIndices", []) => Ty::with_args("deque", &[Ty::tuple(&[Ty::I64, Ty::Char])?]),
        ("SplitWhitespace" | "SplitAsciiWhitespace" | "Lines", []) => {
            Ty::with_args("deque", &[Ty::String])
        }
        ("Iter" | "IntoIter", [_]) => Ty::with_args("deque", args),
        ("Peekable", [Ty::Vec(elem)]) => Ty::with_args("deque", &[**elem]),
        ("Peekable", [inner]) => *inner,
        // With its module before it.
        (short, []) if short != name && LIBRARY_TYPES.contains(&short) => Ty::named(short),
        // A type can hold itself as it is. Whether a value is lent or not makes no difference.
        ("Box" | "Rc" | "Cow", [inner]) => *inner,
        _ => return None,
    })
}

/// Whether Rust has an iterator of this name that goes through a list or a text.
pub(super) fn is_iterator(name: &str) -> bool {
    let known = [
        "Iter",
        "IntoIter",
        "Chars",
        "CharIndices",
        "Lines",
        "SplitWhitespace",
    ];
    known.contains(&crate::defs::last_part(name))
}

/// `std::mem::size_of::<T>()` for a type whose size is the same everywhere: that number. How a
/// type of the program lies in memory is not as in Rust.
pub(super) fn size_of(name: &str, types: &[Ty]) -> Option<Node> {
    if let ("TypeId::of" | "any::TypeId::of" | "std::any::TypeId::of", [ty]) = (name, types) {
        return Some(call(&format!("type_id::<{}>", ty.name()), vec![]));
    }
    if !matches!(
        short(name),
        "size_of" | "mem::size_of" | "std::mem::size_of"
    ) {
        return None;
    }
    let bytes = match types {
        [Ty::I64 | Ty::F64] => 8,
        [Ty::F32 | Ty::Char] => 4,
        [Ty::Bool] => 1,
        [Ty::Int(kind)] => kind.bits() / 8,
        [U128 | I128] => 16,
        _ => return None,
    };
    Some(Node::new(Kind::Int, bytes.to_string(), vec![]))
}

/// Whether `std::f64::consts` has a number of this name beside `PI` and `E`.
fn is_ratio(name: &str) -> bool {
    const KNOWN: [&str; 17] = [
        "TAU",
        "SQRT_2",
        "LN_2",
        "LN_10",
        "LOG2_E",
        "LOG10_E",
        "LOG2_10",
        "LOG10_2",
        "FRAC_PI_2",
        "FRAC_PI_3",
        "FRAC_PI_4",
        "FRAC_PI_6",
        "FRAC_PI_8",
        "FRAC_1_PI",
        "FRAC_2_PI",
        "FRAC_1_SQRT_2",
        "FRAC_2_SQRT_PI",
    ];
    KNOWN.contains(&name)
}

/// A constructor or a constant of a type of Rust.
pub(super) fn variable(name: &str) -> Option<Node> {
    let named = |name: &str| Some(Node::new(Kind::Var, name, vec![]));
    let number = |digits: &str| Some(Node::new(Kind::Int, digits, vec![]));
    let name = short(name);
    let name = name
        .strip_prefix("cmp::")
        .filter(|n| n.starts_with("Ordering::"))
        .unwrap_or(name);
    match name.strip_prefix("Option::").unwrap_or(name) {
        "Ordering::Less" | "Ordering::Equal" | "Ordering::Greater" => named(name),
        "None" => named("none"),
        "PhantomData" | "marker::PhantomData" => named("PhantomData::PhantomData"),
        "f64::consts::PI" | "consts::PI" => named("f64::PI"),
        "f64::consts::E" | "consts::E" => named("f64::E"),
        _ if name.strip_prefix("f64::consts::").is_some_and(is_ratio) => {
            named(&name.replace("consts::", ""))
        }
        _ if name.strip_prefix("consts::").is_some_and(is_ratio) => {
            named(&name.replace("consts::", "f64::"))
        }
        "f32::consts::PI" => named("f32::PI"),
        "f32::consts::E" => named("f32::E"),
        "usize::MAX" => named("u64::MAX"),
        "isize::MAX" => named("i64::MAX"),
        "isize::MIN" => named("i64::MIN"),
        "usize::MIN" => number("0"),
        "fmt::Error" => named("fmt::Error"),
        "time::UNIX_EPOCH" => named("UNIX_EPOCH"),
        "time::SystemTime::UNIX_EPOCH" => named("SystemTime::UNIX_EPOCH"),
        "time::Duration::ZERO" => named("Duration::ZERO"),
        "cmp::Ordering::Less" => named("Ordering::Less"),
        "cmp::Ordering::Equal" => named("Ordering::Equal"),
        "cmp::Ordering::Greater" => named("Ordering::Greater"),
        "usize::BITS" | "isize::BITS" | "i64::BITS" => named("u64::BITS"),
        "process::ExitCode::SUCCESS" => named("ExitCode::SUCCESS"),
        "process::ExitCode::FAILURE" => named("ExitCode::FAILURE"),
        name if is_library_variant(of_library(name)) => named(of_library(name)),
        _ => None,
    }
}

/// The name a variant of `Option` or `Result` has here.
pub(super) fn variant(name: &str) -> &str {
    match name {
        "Some" | "Option::Some" => "some",
        "None" | "Option::None" => "none",
        "Ok" | "Result::Ok" => "ok",
        "Err" | "Result::Err" => "err",
        _ => [
            "std::cmp::",
            "cmp::",
            "std::num::",
            "num::",
            "std::sync::mpsc::",
            "mpsc::",
        ]
        .iter()
        .find_map(|root| name.strip_prefix(root))
        .unwrap_or_else(|| of_library(name)),
    }
}

fn is_library_variant(name: &str) -> bool {
    name.starts_with("Shutdown::")
}

/// `std::net::Shutdown::Both` as `Shutdown::Both`.
fn of_library(name: &str) -> &str {
    let inside = name.strip_prefix("std::").unwrap_or(name);
    let inside = inside.strip_prefix("net::").unwrap_or(inside);
    match is_library_variant(inside) {
        true => inside,
        false => name,
    }
}

pub(super) fn call(name: &str, args: Vec<Node>) -> Node {
    Node::new(Kind::Call, name, args)
}

/// Whether the value has something to do with the standard output.
fn names_stdout(n: &Node) -> bool {
    n.val.contains("stdout") || n.val.contains("stderr") || n.kids.iter().any(names_stdout)
}

fn names_stdin(n: &Node) -> bool {
    n.val.contains("stdin") || n.kids.iter().any(names_stdin)
}

/// What reads a type from JSON is called here, so that the type written after the name stays.
pub(super) fn json_reader(name: &str) -> Option<&'static str> {
    match name {
        "serde_json::from_str" => Some("from_json"),
        "serde_json::from_value" => Some("from_value"),
        _ => None,
    }
}

/// What a call of an associated function of Rust stands for, such as `String::new()`.
pub(super) fn function(name: &str, mut args: Vec<Node>) -> Result<Node, Vec<Node>> {
    let empty = |kind: Kind| Node::new(kind, "", vec![]);
    let of_iter = name.strip_prefix("std::").unwrap_or(name);
    let name = match of_iter.starts_with("iter::") {
        true => of_iter,
        false => short(name),
    };
    let Some((owner, last)) = name.rsplit_once("::") else {
        // `std::str::from_utf8`, whose module is left out by now.
        if name == "from_utf8" {
            return Ok(call("string::of_utf8", args));
        }
        let renamed = variant(name);
        return match renamed == name {
            true => Err(args),
            // `Some(&x)` holds `x`.
            false => Ok(call(renamed, args.into_iter().map(looked_at).collect())),
        };
    };
    if matches!(owner, "Option" | "Result") {
        return Ok(call(variant(last), args));
    }
    let owner = owner.strip_prefix("io::").unwrap_or(owner);
    if matches!(owner, "BufReader" | "BufWriter" | "LineWriter") && !args.is_empty() {
        let inner = args.swap_remove(args.len() - 1);
        // What is written to a file is collected; the standard output does that itself.
        let is_collected = owner != "BufReader" && !names_stdout(&inner) && inner.kind != Kind::Ref;
        return Ok(match is_collected {
            true => call(".buffered", vec![inner]),
            false => inner,
        });
    }
    if matches!(
        (last, args.len()),
        ("new" | "default", 0) | ("with_capacity", 1)
    ) {
        let made = match owner {
            "String" => Some(empty(Kind::Str)),
            "Vec" => Some(empty(Kind::ArrayLit)),
            "HashMap" => Some(call("new_map", vec![])),
            "HashSet" => Some(call("new_set", vec![])),
            "BTreeMap" => Some(call("new_btree_map", vec![])),
            "BTreeSet" => Some(call("new_btree_set", vec![])),
            "VecDeque" => Some(call("new_deque", vec![])),
            "BinaryHeap" => Some(call("new_binary_heap", vec![])),
            // `bool::default()` is `false`, and that of a number with a point is its zero.
            "bool" if last == "default" => Some(Node::new(Kind::Bool, "false", vec![])),
            "f64" if last == "default" => Some(Node::new(Kind::Float, "0.0", vec![])),
            "f32" | "char" if last == "default" => {
                let kind = if owner == "f32" {
                    Kind::Float
                } else {
                    Kind::Int
                };
                let zero = Node::new(kind, "0", vec![]);
                converts_to(owner).map(|to| call(to, vec![zero]))
            }
            _ => None,
        };
        match made {
            Some(made) => return Ok(made),
            // `Default::default()`, a whole number or a type of the program: read further on, and
            // so are others that begin with nothing.
            None if last == "default" || args.is_empty() => {}
            None => return Err(args),
        }
    }
    // `u32::from_le_bytes(part.try_into().unwrap())`
    let is_of_bytes = matches!(last, "from_le_bytes" | "from_be_bytes" | "from_ne_bytes");
    if let Some(kind) = whole(owner).filter(|_| is_of_bytes && args.len() == 1) {
        let size = match kind {
            Ty::Int(kind) => kind.bits() / 8,
            kind if kind.is_wide() => 16,
            _ => 8,
        };
        let bytes = super::lengths::as_array(args.swap_remove(0), size);
        // The lowest byte comes first in this machine too.
        let function = last.replace("_ne_", "_le_");
        return Ok(call(&format!("{}::{function}", kind.name()), vec![bytes]));
    }
    let to = match (owner, last, args.len()) {
        ("process::Command", "new", 1) => "Command::new",
        ("process::ExitCode", "from", 1) => "ExitCode::from",
        ("time::Instant", "now", 0) => "Instant::now",
        ("time::SystemTime", "now", 0) => "SystemTime::now",
        ("time::Duration", "new", 2) => "Duration::new",
        ("time::Duration", "from_secs", 1) => "Duration::from_secs",
        ("time::Duration", "from_millis", 1) => "Duration::from_millis",
        ("time::Duration", "from_micros", 1) => "Duration::from_micros",
        ("time::Duration", "from_nanos", 1) => "Duration::from_nanos",
        ("thread", "sleep", 1) => "sleep",
        ("process::Stdio", "piped", 0) => "Stdio::piped",
        ("process::Stdio", "null", 0) => "Stdio::null",
        ("process::Stdio", "inherit", 0) => "Stdio::inherit",
        // No code runs any more once something went wrong for good.
        ("thread", "panicking", 0) => return Ok(Node::new(Kind::Bool, "false", vec![])),
        ("std::error::Error" | "error::Error", "source", 1) => ".source",
        ("env", "var", 1) => "env_var",
        ("env", "set_var", 2) => "set_env",
        ("env", "remove_var", 1) => "remove_env",
        ("env", "vars", 0) => "env_vars",
        ("env", "current_dir", 0) => "current_dir",
        ("env", "set_current_dir", 1) => "set_current_dir",
        ("env", "temp_dir", 0) => "temp_dir",
        ("fs", "read", 1) => "read_bytes",
        ("fs", "create_dir", 1) => "create_dir",
        ("fs", "create_dir_all", 1) => "create_dir_all",
        ("fs", "remove_file", 1) => "remove_file",
        ("fs", "remove_dir", 1) => "remove_dir",
        ("fs", "remove_dir_all", 1) => "remove_dir_all",
        ("fs", "rename", 2) => "rename",
        ("fs", "copy", 2) => "copy_file",
        ("fs", "metadata", 1) => "metadata",
        ("fs", "symlink_metadata", 1) => "symlink_metadata",
        ("fs", "read_dir", 1) => "read_dir",
        ("fs::File", "open", 1) => "File::open",
        ("fs::File", "create", 1) => "File::create",
        ("fs::OpenOptions", "new", 0) => "OpenOptions::new",
        ("Path" | "path::Path", "new", 1) => "PathBuf::from",
        ("path::PathBuf", "from", 1) => "PathBuf::from",
        ("path::PathBuf", "new", 0) => "PathBuf::new",
        ("env", "current_exe", 0) => "current_exe",
        ("process", "id", 0) => "process_id",
        ("String", "from_utf8_lossy", 1) => "from_utf8_lossy",
        ("String", "from_utf8", 1) => "string::from_utf8",
        ("str", "from_utf8", 1) => "string::of_utf8",
        ("serde_json", "from_str", 1) => "from_json",
        ("serde_json", "from_value", 1) => "from_value",
        ("serde_json", "to_string", 1) => "try_to_json",
        ("serde_json", "to_string_pretty", 1) => "try_to_json_pretty",
        ("serde_json", "to_value", 1) => "to_value",
        ("String", "from", 1) => "to_string",
        ("String", "from_iter", 1) => {
            return Ok(collected(args.swap_remove(0), Some(Ty::String)));
        }
        ("Vec", "from" | "from_iter", 1) => ".to_vec",
        ("HashMap", "from" | "from_iter", 1) => ".to_map",
        ("HashSet", "from" | "from_iter", 1) => ".to_set",
        ("BTreeMap", "from" | "from_iter", 1) => ".to_btree_map",
        ("BTreeSet", "from" | "from_iter", 1) => ".to_btree_set",
        ("VecDeque", "from" | "from_iter", 1) => ".to_deque",
        ("BinaryHeap", "from" | "from_iter", 1) => ".to_binary_heap",
        ("cmp", "Reverse", 1) => last,
        ("char", "from_u32" | "from_digit", _) => {
            return Ok(call(&format!("char::{last}"), args));
        }
        ("iter", "successors", 2) => "std::iter::successors",
        ("iter", "once", 1) => return Ok(Node::new(Kind::ArrayLit, "", args)),
        // `std::iter::zip(&a, &b)` looks at both, as `a.iter().zip(&b)` does.
        ("iter", "zip", 2) => {
            let first = looked_at(args.remove(0));
            args.insert(0, first);
            return Ok(method("zip", args, &[]));
        }
        ("iter", "repeat_n", 2) => return Ok(Node::new(Kind::ArrayRepeat, "", args)),
        ("iter", "empty", 0) => return Ok(empty(Kind::ArrayLit)),
        ("iter", "repeat" | "repeat_with" | "from_fn", 1) => {
            return Ok(call(&format!("std::iter::{last}"), args));
        }
        ("Default" | "default::Default" | "Box" | "Rc", "default", 0) => "empty",
        ("From" | "Into" | "convert::From" | "convert::Into", "from" | "into", 1)
        | ("Box" | "Rc", "from", 1) => ".into",
        ("Box" | "Rc", "new", 1) => return Ok(args.swap_remove(0)),
        ("Cow", "Owned" | "Borrowed" | "from", 1) => {
            return Ok(call("clone", vec![looked_at(args.swap_remove(0))]));
        }
        ("Rc", "clone", 1) => last,
        // The only number that becomes a character by this is a `u8`.
        ("char", "from", 1) => "to_char::<u8>",
        (_, "from", 1) if converts_to(owner).is_some() => converts_to(owner).unwrap_or(last),
        (_, "default", 0) if whole(owner).is_some() => {
            let ty = whole(owner).unwrap_or(Ty::I64);
            return Ok(call(&format!("empty::<{}>", ty.name()), args));
        }
        (_, "from_str", 1) if read_as(owner).is_some() => {
            let types = read_as(owner).into_iter().collect::<Vec<Ty>>();
            return Ok(method("parse", args, &types));
        }
        ("cmp", "max" | "min", 2) | ("process", "exit", 1) => last,
        // The function of a trait, which every value has that can be compared.
        ("Ord" | "cmp::Ord", "max" | "min" | "cmp", 2)
        | ("Ord" | "cmp::Ord", "clamp", 3)
        | ("PartialOrd" | "cmp::PartialOrd", "partial_cmp", 2) => {
            let first = looked_at(args.remove(0));
            args.insert(0, first);
            return Ok(method(last, args, &[]));
        }
        ("mem", "replace", 2) | ("mem", "take" | "drop" | "forget", 1) => last,
        ("cmp", "max_by", 3) => "std::max_of_by",
        ("cmp", "min_by", 3) => "std::min_of_by",
        ("cmp", "max_by_key", 3) => "std::max_of_by_key",
        ("cmp", "min_by_key", 3) => "std::min_of_by_key",
        ("mem", "swap", 2) => "exchange",
        ("io", "stdin" | "stdout" | "stderr" | "sink", 0) => last,
        ("io", "copy", 2) => "copy_stream",
        ("io", "empty", 0) => "empty_input",
        (_, "fmt", 2) if owner.ends_with("Display") => return Ok(method("fmt", args, &[])),
        (_, "fmt", 2) if owner.ends_with("Debug") => return Ok(debug_of(args)),
        (_, "fmt", 2) if format_of(owner).is_some() => {
            return Ok(handed_on(format_of(owner).unwrap_or_default(), args));
        }
        ("io", "read_to_string", 1) if names_stdin(&args[0]) => {
            return Ok(call("ok", vec![call("read_input", vec![])]))
        }
        ("io", "read_to_string", 1) => "read_stream",
        ("fs", "read_to_string", 1) => "read_file",
        ("fs", "write", 2) => {
            let is_bytes = matches!(args[1].kind, Kind::ArrayLit | Kind::ArrayRepeat);
            if args[1].kind == Kind::Call && args[1].val == ".bytes" {
                let text = args.pop().into_iter().flat_map(|n| n.kids);
                args.extend(text);
                "write_file"
            } else if is_bytes {
                "write_bytes"
            } else {
                "write_file"
            }
        }
        ("env", "args", 0) => "all_args",
        ("Any" | "any::Any", "type_id", 1) => "type_id_of",
        (of, ..) if LIBRARY_TYPES.contains(&of) => return Ok(call(name, args)),
        // The functions of these types are in modules of the library.
        ("usize", ..) => return Ok(call(&format!("u64::{last}"), args)),
        ("isize", ..) => return Ok(call(&format!("i64::{last}"), args)),
        ("String" | "str", ..) => return Ok(call(&format!("string::{last}"), args)),
        ("Vec", ..) => return Ok(call(&format!("vec::{last}"), args)),
        _ => return Err(args),
    };
    Ok(call(to, args))
}

/// Which arrays there are in the type of a variable. An array inside of something else is
/// read as a list, and does not say any more how many elements it starts with.
#[derive(Clone)]
pub(super) struct DefaultFor {
    /// The lengths if the type is an array, the outer one first.
    pub(super) whole: Vec<u32>,
    pub(super) all: Vec<u32>,
    /// How many lambdas there were around the variable.
    pub(super) lambdas: u32,
}

impl DefaultFor {
    pub(super) fn new(ty: Option<Ty>, all: Vec<u32>, lambdas: u32) -> DefaultFor {
        let mut whole = Vec::new();
        let mut inner = ty;
        while let Some(Ty::Arr(elem, count)) = inner {
            whole.push(count);
            inner = Some(*elem);
        }
        DefaultFor {
            whole,
            all,
            lambdas,
        }
    }

    /// What `Default::default()` is at a point with so many lambdas around it. `None` when
    /// that cannot be told.
    pub(super) fn value(&self, lambdas: u32) -> Option<Node> {
        let lengths = match (self.lambdas == lambdas, self.all.as_slice()) {
            (true, _) => &self.whole,
            (_, []) => &self.all,
            // `(0..n).map(|_| Default::default())` for a list of arrays.
            (_, [_]) if self.whole.is_empty() => &self.all,
            _ => return None,
        };
        let empty = call("empty", vec![]);
        Some(lengths.iter().rev().fold(empty, |value, count| {
            let count = Node::new(Kind::Int, count.to_string(), vec![]);
            Node::new(Kind::ArrayRepeat, "", vec![value, count])
        }))
    }
}

/// Whether a map gives a new entry this value anyway.
fn is_start(value: &Node) -> bool {
    match value.kind {
        Kind::Int => value.val == "0",
        Kind::Float => value.val == "0.0",
        Kind::Str | Kind::ArrayLit => value.val.is_empty() && value.kids.is_empty(),
        Kind::Call => value.kids.is_empty() && value.val.starts_with("new_"),
        // `or_insert_with(Vec::new)`
        // `Vec::new` as a function
        Kind::Lambda => matches!(&value.kids[..], [body] if is_start(&body.kids[0])),
        _ => false,
    }
}

/// What is only said about something that gives its values one by one, with one argument and
/// with none: no list, text or `Option` has a function of that name which changes it.
const TAKES_ONE: [&str; 15] = [
    "take",
    "skip",
    "take_while",
    "skip_while",
    "map_while",
    "filter_map",
    "for_each",
    "step_by",
    "zip",
    "chain",
    "any",
    "all",
    "position",
    "nth",
    "inspect",
];
const TAKES_NONE: [&str; 4] = ["collect", "enumerate", "peekable", "sum"];

/// Whether an end of the range that is asked for a value is a number with a point, and the
/// value a place, which can be looked at twice.
fn is_between_points(args: &[Node]) -> bool {
    fn is_point(n: &Node) -> bool {
        n.kind == Kind::Float || n.kind == Kind::Unary && is_point(&n.kids[0])
    }
    fn calls(n: &Node) -> bool {
        n.kind == Kind::Call || n.kids.iter().any(calls)
    }
    let x = &args[1];
    let x = if x.kind == Kind::Ref { &x.kids[0] } else { x };
    args[0].kids.iter().any(is_point) && (is_place(x) && !calls(x) || is_point(x))
}

/// What `receiver.name::<types>(args)` is called here. `args` starts with the receiver.
pub(super) fn method(name: &str, mut args: Vec<Node>, types: &[Ty]) -> Node {
    // The function says whether it changes what it is called on.
    let receiver = args.remove(0);
    // `m.entry(k).or_default().len()` adds the entry although it is only looked at.
    let is_added = is_new_entry(&receiver) && !changes::is_known_change(name);
    // `(&mut numbers).take(2)` takes them out of what gives them, which goes on after that.
    let goes_on = !is_added
        && receiver.kind == Kind::Ref
        && receiver.val == "&mut"
        && is_place(&receiver.kids[0])
        && args.len() == usize::from(TAKES_ONE.contains(&name))
        && (TAKES_ONE.contains(&name) || TAKES_NONE.contains(&name));
    let receiver = match goes_on {
        true => call(".by_ref", vec![place_of(receiver)]),
        false if is_added || changes::is_new_lent(&receiver) => receiver,
        false => place_of(receiver),
    };
    args.insert(0, receiver);
    // `list.extend(&mut numbers.by_ref().take(2))`
    if name == "extend" && args.len() == 2 {
        let is_made = |a: &Node| a.kind == Kind::Ref && a.val == "&mut" && !is_place(&a.kids[0]);
        if is_made(&args[1]) {
            let made = args.swap_remove(1).kids.swap_remove(0);
            args.push(made);
        }
    }
    let count = args.len();
    let inner = args[0].val.clone();
    // `(0..3).to_vec::<u8>()` as it is printed.
    const MAKES: [&str; 5] = ["to_vec", "to_set", "to_map", "to_btree_map", "to_btree_set"];
    if count == 1 && !types.is_empty() && MAKES.contains(&name) {
        return call(&super::said::making(&format!(".{name}"), types), args);
    }
    if count == 1 && SAYS_NOTHING.contains(&name) {
        return args.swap_remove(0);
    }
    // Whether all went well is not asked where nothing but writing is done.
    let name = match name {
        "try_for_each" if count == 2 => {
            let (each, how) = match super::traits::only_writes(args.remove(1)) {
                (each, true) => (each, "for_each"),
                (each, false) => (each, name),
            };
            args.push(each);
            how
        }
        _ => name,
    };
    args = match elements::method(name, args) {
        Ok(done) => return done,
        Err(args) => args,
    };
    let on = |kind: Kind, val: &str, count: usize| {
        args[0].kind == kind && inner == val && args[0].kids.len() == count
    };
    match name {
        // What it is to change is found where it is, by a loop or a pattern.
        "iter_mut" if count == 1 => call(".iter_mut", args),
        "for_each" if count == 2 && on(Kind::Call, ".iter_mut", 1) => {
            // The function says that it changes the list, and nobody writes `&mut` before a dot.
            let list = place_of(args.remove(0).kids.swap_remove(0));
            let list = match changes::is_part(&list) {
                true => lent(list),
                false => list,
            };
            args.insert(0, list);
            call(".change_each", args)
        }
        "as_deref_mut" if count == 1 => call(".as_mut", args),
        "into_owned" if count == 1 => call("clone", args),
        "as_mut_slice" if count == 1 => lent(args.swap_remove(0)),
        "as_bytes" | "into_bytes" if count == 1 => call(".bytes", args),

        // As many as the string has.
        "len" | "is_empty" if on(Kind::Call, ".bytes", 1) => {
            call(&format!(".{name}"), args.swap_remove(0).kids)
        }
        "collect" if count == 1 => collected(args.swap_remove(0), types.first().copied()),
        "parse" if matches!(types, [Ty::I64]) => call(".try_i64", args),
        "parse" if matches!(types, [Ty::F64]) => call(".try_f64", args),
        "parse" if matches!(types, [Ty::F32]) => call(".try_f32", args),
        "parse" if matches!(types, [Ty::Bool]) => call(".try_bool", args),
        "parse" if matches!(types, [Ty::Char]) => call(".try_char", args),
        "parse" if matches!(types, [Ty::String]) => call(".try_string", args),
        "parse" if matches!(types, [Ty::Int(_) | U128 | I128]) => {
            call(&format!("{}::parsed", types[0].name()), args)
        }
        // What `FromStr` says about a type of the program.
        "parse" if matches!(types, [Ty::Named(name, _)] if name.starts_with(char::is_uppercase)) => {
            call(&format!("{}::from_str", types[0].name()), args)
        }
        "unwrap" | "expect" if of_some(&args[0]).is_some() => args.swap_remove(0),
        "unwrap" | "expect" if without_option(&args[0]).is_some() && !is_made(&args[0]) => {
            let mut found = args.swap_remove(0);
            found.val = without_option(&found).unwrap_or_default().to_string();
            found
        }
        "unwrap" | "expect" | "ok" if writes(&args[0]) => args.swap_remove(0),
        "unwrap" | "expect"
            if on(Kind::Call, "std::call", 1) && args[0].kids[0].kind == Kind::Var =>
        {
            let function = args.swap_remove(0).kids.swap_remove(0).val;
            call(&function, vec![])
        }
        // `thread::Builder::new().stack_size(n).spawn(f).unwrap().join()`
        "join" if on(Kind::Call, ".unwrap", 1) && args[0].kids[0].val == ".spawn" => {
            let mut spawned = args.swap_remove(0).kids.swap_remove(0).kids;
            call("std::call", spawned.split_off(1))
        }
        "join" if on(Kind::Call, "thread::spawn", 1) || on(Kind::Call, "std::thread::spawn", 1) => {
            call("std::call", args.swap_remove(0).kids)
        }
        "unwrap_or" | "unwrap_or_default" | "unwrap_or_else" | "map" | "map_or" | "is_some"
        | "is_none" | "ok_or" | "and_then"
            if of_some(&args[0]).is_some() =>
        {
            let first = as_option(args.remove(0));
            args.insert(0, first);
            call(&format!(".{name}"), args)
        }
        // `file.take(100).read_to_string(&mut text)`
        "read_to_string" if count == 2 && on(Kind::Call, ".take", 2) => {
            let text = args.pop();
            args = args.swap_remove(0).kids;
            if args[0].kind == Kind::Call && args[0].val == ".by_ref" {
                args[0] = args[0].kids[0].clone();
            }
            args.extend(text);
            call(".read_part", args)
        }
        // What a function for `Display` writes with.
        "write_str" if count == 2 => call(".write_text", args),
        "pad" if count == 2 => call(".pad_text", args),
        "write_char" if count == 2 && (args[1].kind == Kind::Char || is_into(&args[1])) => {
            call(".push", args)
        }
        "write_char" if count == 2 => {
            let text = call("to_string", vec![args.remove(1)]);
            args.push(text);
            call(".write_text", args)
        }
        "write_fmt" if count == 2 => {
            let text = call("to_string", vec![args.remove(1)]);
            args.push(text);
            call(".write_text", args)
        }
        "write_all" if count == 2 && args[1].kind == Kind::Call && args[1].val == ".bytes" => {
            let text = args.swap_remove(1).kids;
            args.extend(text);
            call(".write_text", args)
        }
        "fmt" if count == 2 => {
            let text = call(".to_string", vec![args.remove(0)]);
            args.push(text);
            call(".write_shown", args)
        }
        // `.map(Some)`: what makes a value, as a function.
        "map" | "and_then" | "map_err" | "flat_map" | "filter_map"
            if count == 2 && makes_value(&args[1]) =>
        {
            let made = args.swap_remove(1);
            args.push(maker(made));
            call(&format!(".{name}"), args)
        }
        "take" if on(Kind::Call, "std::iter::repeat", 1) => {
            let value = args.remove(0).kids;
            args.splice(0..0, value);
            Node::new(Kind::ArrayRepeat, "", args)
        }
        // Of which type the numbers are is said nowhere else.
        "sum" | "product" if super::said::is_total(&args[0], types) => {
            call(&format!(".{name}::<{}>", types[0].name()), args)
        }
        // `(3..).contains(&x)`, without going through what never ends.
        "contains" if count == 2 && args[0].kind == Kind::Range && args[0].val == "a.." => {
            let from = args.remove(0).kids.swap_remove(0);
            let x = looked_at(args.swap_remove(0));
            Node::new(Kind::Binary, "<=", vec![from, x])
        }
        // `(0.0..=1.0).contains(&x)`: there are no ranges of numbers with a point.
        "contains" if count == 2 && args[0].kind == Kind::Range && is_between_points(&args) => {
            let (range, x) = (args.remove(0), looked_at(args.remove(0)));
            let last = if range.val.contains('=') { "<=" } else { "<" };
            let is_from = range.val.starts_with('a');
            let mut ends = range.kids.into_iter();
            let side = |op: &str, a: Node, b: Node| Node::new(Kind::Binary, op, vec![a, b]);
            let from = if is_from { ends.next() } else { None };
            let from = from.map(|from| side("<=", from, x.clone()));
            let to = ends.next().map(|to| side(last, x, to));
            match (from, to) {
                (Some(from), Some(to)) => side("&&", from, to),
                (one, other) => one.or(other).unwrap_or_else(|| call("empty", vec![])),
            }
        }
        // `x.zip(1..)` counts along.
        "zip"
            if count == 2
                && args[1].kind == Kind::Range
                && args[1].val == "a.."
                && args[1].kids[0].kind != Kind::Char
                && !is_lazy(&args[0], false)
                && !super::late::shows_itself(&args[0]) =>
        {
            let from = args.swap_remove(1).kids;
            args.extend(from);
            call(".zip_from", args)
        }
        // The other list is empty then.
        "append" if count == 2 && args[1].kind == Kind::Ref && args[1].val == "&mut" => {
            call(".append_from", args)
        }
        "drain" if count == 2 && args[1].kind == Kind::Range && args[1].kids.is_empty() => {
            args.truncate(1);
            call("take", vec![Node::new(Kind::Ref, "&mut", args)])
        }
        "contains"
            if count == 2 && args[0].kind == Kind::Range && within::is_only_asked(&args[0]) =>
        {
            within::compared(&args[0], &args[1]).unwrap_or_else(|| call(".contains", args))
        }
        // `fold(0.0, f32::max)`: it starts with what the function takes.
        "fold" if count == 3 && takes_short(&args[2]) && within::is_with_point(&args[1]) => {
            let start = call("to_f32", vec![args[1].clone()]);
            args[1] = start;
            call(".fold", args)
        }
        // The end is not known here, and what the list is may do something when it is asked twice.
        "drain" | "splice" | "replace_range"
            if count >= 2 && matches!(args[1].val.as_str(), "a.." | "..") && has_call(&args[0]) =>
        {
            if args[1].val == ".." {
                let span = args[1].span;
                let zero = Node::new(Kind::Int, "0", vec![]).at(span);
                args[1] = Node::new(Kind::Range, "a..", vec![zero]).at(span);
            }
            call(&format!(".{name}"), args)
        }
        // A place in a list up to its end, or from its start.
        "drain" | "splice" | "replace_range" | "extend_from_within" | "copy_within"
            if count >= 2
                && args[1].kind == Kind::Range
                && matches!(args[1].val.as_str(), "a.." | "..b" | "..=b" | "..") =>
        {
            let ends = args.remove(1);
            let (list, span) = (args[0].clone(), ends.span);
            let zero = || Node::new(Kind::Int, "0", vec![]).at(span);
            let length = || call("len", vec![list.clone()]).at(span);
            let mut kids = ends.kids;
            match ends.val.as_str() {
                "a.." => kids.push(length()),
                "..b" | "..=b" => kids.insert(0, zero()),
                _ => kids = vec![zero(), length()],
            }
            let how = if ends.val == "..=b" { "a..=b" } else { "a..b" };
            args.insert(1, Node::new(Kind::Range, how, kids).at(span));
            method(name, args, types)
        }
        // What is left of the list after the parts of `v.chunks_exact(n)`.
        "remainder" if count == 1 && on(Kind::Call, ".chunks_exact", 2) => {
            call(".chunks_exact_remainder", args.swap_remove(0).kids)
        }
        // `m.range(a..b)`: the bounds are keys, which need not be numbers.
        "range" if count == 2 && args[1].kind == Kind::Range => {
            let ends = args.swap_remove(1);
            let function = match ends.val.as_str() {
                "a..b" => ".range_to",
                "a..=b" => ".range_through",
                "a.." => ".range_from",
                "..b" => ".range_before",
                "..=b" => ".range_up_to",
                _ => ".range_all",
            };
            args.extend(ends.kids.into_iter().map(looked_at));
            call(function, args)
        }
        "range" if count == 2 && args[1].kind == Kind::StructLit => match bounds::of(args) {
            Ok((function, args)) => call(function, args),
            Err(args) => call(".range", args),
        },
        // `v.get(a..b)`
        "get" if count == 2 && args[1].kind == Kind::Range => {
            let range = args.swap_remove(1);
            let ends = changes::ends_of(range, &args[0]);
            args.extend(ends);
            call(".get_part", args)
        }
        // `v[a..b].sort()`
        name if changes::is_for_part(name) && changes::is_part(&args[0]) => {
            let part = args.remove(0);
            args.insert(0, changes::lent(part));
            call(&format!(".{name}"), args)
        }
        // A character in upper case can be several in Rust; here it is one.
        "flat_map" if count == 2 && gives_character(&args[1]) => call(".map", args),
        // The first of what was made for it; a variable goes on with the rest.
        "next" if count == 1 && !is_place(&args[0]) => call(".first", args),
        "next_back" if count == 1 => match is_place(&args[0]) {
            true => call(".pop_back", args),
            // The functions of the chain are called for the last value first.
            false if has_function(&args[0]) => call(".first", vec![call(".rev", args)]),
            false => call(".last", args),
        },
        // `c.is_digit(10)`
        "is_digit" if count == 2 && args[1].val == "10" => {
            args.truncate(1);
            call(".is_ascii_digit", args)
        }
        "is_digit" if count == 2 => call(".is_some", vec![call(".to_digit", args)]),
        // `m.entry(k).and_modify(change).and_modify(more)` is one change after the other.
        "and_modify"
            if count == 2
                && on(Kind::Call, ".and_modify", 2)
                && are_for_the_same(&args[0].kids[1], &args[1]) =>
        {
            let more = args.pop().and_then(|mut f| f.kids.pop());
            let mut both = args.swap_remove(0);
            if let Some(body) = both.kids[1].kids.last_mut() {
                body.kids.extend(more.map(|b| b.kids).unwrap_or_default());
            }
            both
        }
        // `m.entry(k).and_modify(change).or_insert(value)`
        "or_default" | "or_insert" | "or_insert_with"
            if on(Kind::Call, ".and_modify", 2) && args[0].kids[0].val == ".entry" =>
        {
            let value = args.split_off(1).pop();
            let mut changed = args.swap_remove(0).kids;
            let change = changed.pop();
            let mut all = changed.swap_remove(0).kids;
            let shows = change.as_ref().is_some_and(crate::template::acts);
            all.extend(change);
            all.push(value.unwrap_or_else(|| call("empty", vec![])));
            match name {
                "or_insert_with" => call(".modify_or_insert_with", all),
                // The value is worked out in any case, and after the change.
                _ if shows && all.last().is_some_and(crate::template::acts) => {
                    let value = all.pop().into_iter().collect();
                    let body = Node::new(Kind::Block, "", value);
                    all.push(Node::new(Kind::Lambda, "", vec![body]));
                    call(".modify_then_insert", all)
                }
                _ => call(".modify_or_insert", all),
            }
        }
        // A character in upper case can be several in Rust, to which others are added.
        "chain" if on(Kind::Call, ".to_uppercase", 1) || on(Kind::Call, ".to_lowercase", 1) => {
            let first = args.remove(0);
            args.insert(0, Node::new(Kind::ArrayLit, "", vec![first]));
            call(".chain", args)
        }
        "or_default" | "or_insert" | "or_insert_with" if on(Kind::Call, ".entry", 2) => {
            if args.get(1).is_none_or(is_start) {
                let place = args.swap_remove(0).kids;
                let place = place.into_iter().map(looked_at).collect();
                return lent(Node::new(Kind::Index, "", place));
            }
            let value = args.swap_remove(1);
            let mut all = args.swap_remove(0).kids;
            all.push(value);
            call(&format!(".{name}"), all)
        }
        _ => call(&format!(".{name}"), args),
    }
}

/// Whether two lambdas are blocks for one parameter of the same name, so that they can be one.
fn are_for_the_same(a: &Node, b: &Node) -> bool {
    let is_plain =
        |f: &Node| f.kind == Kind::Lambda && f.kids.len() == 2 && f.kids[1].kind == Kind::Block;
    let declares = |f: &Node| {
        let steps = f.kids[1].kids.iter();
        steps
            .clone()
            .any(|s| matches!(s.kind, Kind::Let | Kind::LetMut | Kind::LetTuple))
    };
    is_plain(a) && is_plain(b) && a.kids[0].val == b.kids[0].val && !declares(a)
}

/// A function of a type of Rust as a value, as in `.map(String::from)`: a lambda that
/// calls it. `says_kind` is whether it has to say what kind of number it takes, as in
/// `.map(i8::abs)` for what was read.
pub(super) fn function_path(name: &str, types: &[Ty], says_kind: bool) -> Option<Node> {
    let (owner, last) = short(name).rsplit_once("::")?;
    if let Some(reader) = super::said::reader(name) {
        return Some(function_of(&["x"], |args| method(reader, args, types)));
    }
    // `std::cmp::max`
    let of_two = OF_TWO.contains(&last);
    if of_two && (owner == "cmp" || owner == "std::cmp") {
        return Some(function_of(&["a", "b"], |args| method(last, args, types)));
    }
    // `.or_insert_with(Stats::default)` and `.unwrap_or_else(Default::default)`
    if last == "default" && owner.starts_with(char::is_uppercase) {
        let made = match owner {
            "Default" => call("empty", vec![]),
            _ => Node::new(Kind::Call, name, vec![]),
        };
        let body = Node::new(Kind::Block, "", vec![made]);
        return Some(Node::new(Kind::Lambda, "", vec![body]));
    }
    // `.map_err(AppError::from)`: which function that is follows from the value.
    // The same for `.map(Duration::from_secs)`, which has to know where it is called.
    let of_time = crate::defs::last_part(owner) == "Duration" && last.starts_with("from_");
    let converts = last == "from" && owner.starts_with(char::is_uppercase) || of_time;
    let is_type = converts
        || matches!(
            owner,
            "String"
                | "str"
                | "char"
                | "Vec"
                | "Option"
                | "Result"
                | "ToString"
                | "Clone"
                | "Into"
                | "f64"
                | "f32"
                | "i64"
                | "HashMap"
                | "HashSet"
                | "VecDeque"
                | "PoisonError"
                | "OsStr"
                | "ffi::OsStr"
        )
        || whole(owner).is_some();
    if !is_type || !last.starts_with(|c: char| c.is_ascii_lowercase()) {
        return None;
    }
    if last == "new" {
        let made = function(name, vec![]).ok()?;
        let body = Node::new(Kind::Block, "", vec![made]);
        return Some(Node::new(Kind::Lambda, "", vec![body]));
    }
    let number = whole(owner).or(match owner {
        "f64" => Some(Ty::F64),
        "f32" => Some(Ty::F32),
        _ => None,
    });
    let number = number.filter(|_| says_kind);
    // The exponent is a number of another kind.
    let count = if matches!(last, "pow" | "powi") { 1 } else { 2 };
    if of_two {
        // `fold(0, u8::wrapping_add)`: the start does not say of what kind it is.
        let goes_by_kind = last == "pow" || last.contains('_') && !last.ends_with("cmp");
        let made = function_of(&["a", "b"], |args| {
            match whole(owner).filter(|_| goes_by_kind) {
                Some(_) => function(name, args).unwrap_or_else(|args| call(name, args)),
                None => method(last, args, types),
            }
        });
        return Some(with_kind(made, number, count));
    }
    // What makes a value of the type, which is no method of what it is made of.
    let makes = matches!(last, "from" | "try_from" | "from_str" | "from_u32");
    let made = function_of(&["x"], |args| match function(name, args.clone()) {
        Ok(known) if makes => known,
        _ if converts || makes => call(name, args),
        _ => method(last, args, types),
    });
    Some(with_kind(made, number.filter(|_| !makes), 1))
}

/// The lambda with the type of its first `count` parameters, if there is one to say.
fn with_kind(mut lambda: Node, ty: Option<Ty>, count: usize) -> Node {
    if let Some(ty) = ty {
        for param in lambda.kids.iter_mut().take(count) {
            let node = Node::new(Kind::Type, ty.name(), vec![]);
            node.ty.set(ty);
            param.kids.push(node);
        }
    }
    lambda
}

/// Whether the first parameter of a lambda is said to be an `f32`.
fn takes_short(lambda: &Node) -> bool {
    let first = lambda.kids.first().filter(|_| lambda.kind == Kind::Lambda);
    let ty = first.and_then(|param| param.kids.first()?.ty.get());
    ty == Some(Ty::F32)
}

/// Functions of numbers and other values that take another one, as in
/// `v.fold(0.0, f64::max)`.
const OF_TWO: [&str; 34] = [
    "max",
    "min",
    "cmp",
    "partial_cmp",
    "total_cmp",
    "pow",
    "powi",
    "powf",
    "atan2",
    "hypot",
    "copysign",
    "rem_euclid",
    "div_euclid",
    "wrapping_add",
    "wrapping_sub",
    "wrapping_mul",
    "saturating_add",
    "saturating_sub",
    "checked_add",
    "checked_sub",
    "checked_mul",
    "checked_div",
    "checked_rem",
    "checked_pow",
    "saturating_mul",
    "saturating_pow",
    "wrapping_div",
    "wrapping_rem",
    "wrapping_pow",
    "overflowing_add",
    "overflowing_sub",
    "overflowing_mul",
    "log",
    "abs_diff",
];

/// A lambda with these names, and what it gives for them.
pub(super) fn function_of(names: &[&str], value: impl FnOnce(Vec<Node>) -> Node) -> Node {
    let of_kind = |kind: Kind| names.iter().map(move |n| Node::new(kind, *n, vec![]));
    let body = Node::new(Kind::Block, "", vec![value(of_kind(Kind::Var).collect())]);
    Node::new(
        Kind::Lambda,
        "",
        of_kind(Kind::Bind).chain([body]).collect(),
    )
}

/// Whether a lambda gives `c.to_uppercase()` or the like.
fn gives_character(f: &Node) -> bool {
    let last = f.kids.last().and_then(|body| body.kids.last());
    let known = [
        ".to_uppercase",
        ".to_lowercase",
        ".to_ascii_uppercase",
        ".to_ascii_lowercase",
    ];
    f.kind == Kind::Lambda
        && last.is_some_and(|v| {
            v.kind == Kind::Call && known.contains(&v.val.as_str()) && v.kids.len() == 1
        })
}

/// Whether a name alone stands for what puts a value into `Some`, `Ok`, `Err` or a variant or
/// a struct of the program. Where a function is called for it can be nothing else.
fn makes_value(n: &Node) -> bool {
    let known = ["some", "ok", "err"];
    let last = n.val.rsplit("::").next().unwrap_or(&n.val);
    let is_declared = last.starts_with(char::is_uppercase) && !n.val.contains('.');
    n.kind == Kind::Var && (known.contains(&variant(&n.val)) || is_declared)
}

/// What is given to a function: `Some`, `Ok` or `Err` alone is what puts a value into it, and
/// `Ord::max` is `|a, b| a.max(b)`.
pub(super) fn as_function(given: Node) -> Node {
    if given.kind != Kind::Var {
        return given;
    }
    let makers = [
        "Some",
        "Ok",
        "Err",
        "Option::Some",
        "Result::Ok",
        "Result::Err",
    ];
    if makers.contains(&given.val.as_str()) {
        return maker(given);
    }
    let path = given.val.strip_prefix("std::").unwrap_or(&given.val);
    let of_two = match path.strip_prefix("cmp::").unwrap_or(path) {
        "Ord::max" => ".max",
        "Ord::min" => ".min",
        "Ord::cmp" => ".cmp",
        "PartialOrd::partial_cmp" => ".partial_cmp",
        _ => return given,
    };
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(given.span);
    let named = |kind: Kind| ["a", "b"].map(|name| new(kind, name, vec![]));
    let called = new(Kind::Call, of_two, named(Kind::Var).to_vec());
    let body = new(Kind::Block, "", vec![called]);
    let parts = named(Kind::Bind).into_iter().chain([body]);
    new(Kind::Lambda, "", parts.collect())
}

/// `|x| x.clone()`
pub(super) fn cloner(span: crate::ast::Span) -> Node {
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
    let copy = new(Kind::Call, ".clone", vec![new(Kind::Var, "x", vec![])]);
    let body = new(Kind::Block, "", vec![copy]);
    new(Kind::Lambda, "", vec![new(Kind::Bind, "x", vec![]), body])
}

/// `|x| Some(x)` for `Some`.
fn maker(name: Node) -> Node {
    let span = name.span;
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
    let made = new(
        Kind::Call,
        variant(&name.val),
        vec![new(Kind::Var, "x", vec![])],
    );
    let body = new(Kind::Block, "", vec![made]);
    new(Kind::Lambda, "", vec![new(Kind::Bind, "x", vec![]), body])
}

/// Whether `n` writes text somewhere. In Rust that can fail; here a program ends then.
pub(super) fn writes(n: &Node) -> bool {
    let known = [
        ".write_text",
        ".write_line",
        ".write_shown",
        ".write_debug",
        ".pad_text",
        ".pad_integral",
        ".flush",
    ];
    let ends_so = |block: &Node| block.kids.last().is_some_and(writes);
    if n.kind == Kind::Match {
        return n.kids[1..]
            .iter()
            .all(|arm| arm.kids.last().is_some_and(ends_so));
    }
    // Nothing asks what became of a `for_each` but `?` after a `try_for_each`.
    if n.kind == Kind::Call && matches!(&*n.val, ".for_each" | ".change_each") {
        let lambda = n.kids.last().filter(|f| f.kind == Kind::Lambda);
        let mut ends = Vec::new();
        if let Some(body) = lambda.and_then(|f| f.kids.last()) {
            crate::ast::ends_of(body, &mut ends);
        }
        let value = |s: &&Node| match s.kind {
            Kind::ExprStmt => writes(&s.kids[0]),
            _ => writes(s),
        };
        return ends.iter().any(value);
    }
    let is_added = |c: &Node| c.kind == Kind::Char || is_into(c);
    if n.kind == Kind::Call && n.val == ".push" && n.kids.len() == 2 && is_added(&n.kids[1]) {
        return true;
    }
    n.kind == Kind::Call
        && (known.contains(&n.val.as_str()) || n.val.starts_with(".write_as_") && n.kids.len() == 2)
}

/// What `fmt::LowerHex::fmt(&value, f)` is called here.
fn format_of(owner: &str) -> Option<&'static str> {
    let of = crate::defs::last_part(owner);
    let known = crate::defs::FORMATS.iter().find(|(name, ..)| *name == of);
    known.map(|(_, _, hand)| *hand)
}

/// `value.fmt(f)` for `LowerHex` and the like, by the function `name`.
pub(super) fn handed_on(name: &str, mut args: Vec<Node>) -> Node {
    let value = looked_at(args.remove(0));
    args.push(value);
    call(name, args)
}

/// `value.fmt(f)` for `Debug`.
pub(super) fn debug_of(mut args: Vec<Node>) -> Node {
    let value = looked_at(args.remove(0));
    args.push(value);
    call(".write_debug", args)
}

/// `list[index]`. A string has its bytes as elements, so no list of them is made.
pub(super) fn element(list: Node, index: Node) -> Node {
    let mut list = place_of(list);
    if list.kind == Kind::Call && list.val == ".bytes" && index.kind != Kind::Range {
        list = list.kids.swap_remove(0);
    }
    Node::new(Kind::Index, "", vec![list, looked_at(index)])
}

pub(super) fn is_place(n: &Node) -> bool {
    matches!(n.kind, Kind::Var | Kind::Field | Kind::Index)
}

/// What `unzip` and `partition` make their two collections of, by the types at the call or the
/// type that is wanted there, unless both are lists.
pub(super) fn two_kinds(name: &str, types: &[Ty], wanted: Option<Ty>) -> Option<[Ty; 2]> {
    let kinds = match (name, types) {
        ("unzip", [_, _, first, second]) => [*first, *second],
        ("partition", [both, _]) => [*both, *both],
        (_, []) => match wanted?.tuple_parts()? {
            [first, second] => [*first, *second],
            _ => return None,
        },
        _ => return None,
    };
    let is_list = |ty: &Ty| matches!(ty, Ty::Vec(_) | Ty::Named("_", _));
    (!kinds.iter().all(is_list)).then_some(kinds)
}

/// `pairs.unzip()` with a function for each of the lists that makes the collection of it.
pub(super) fn into_two(n: Node, kinds: [Ty; 2]) -> Node {
    let into = match n.val.as_str() {
        ".unzip" => ".unzip_into",
        ".partition" => ".partition_into",
        _ => return n,
    };
    let span = n.span;
    let new = |kind, val: &str, kids| Node::new(kind, val, kids).at(span);
    let mut kids = n.kids;
    kids.extend(kinds.map(|kind| {
        let made = collected(new(Kind::Var, "all", vec![]), Some(kind));
        let body = new(Kind::Block, "", vec![made]);
        new(Kind::Lambda, "", vec![new(Kind::Bind, "all", vec![]), body])
    }));
    call(into, kids).at(span)
}

/// `list` as the kind of collection `.collect()` makes of it.
fn collected(list: Node, to: Option<Ty>) -> Node {
    let to = match to {
        Some(Ty::String) => {
            let nothing = Node::new(Kind::Str, "", vec![]);
            return call(".join", vec![list, nothing]);
        }
        Some(Ty::Named("set", of)) => &super::said::making(".to_set", of),
        Some(Ty::Named("map", of)) => &super::said::making(".to_map", of),
        Some(Ty::Named("BTreeMap", of)) => &super::said::making(".to_btree_map", of),
        Some(Ty::Named("BTreeSet", of)) => &super::said::making(".to_btree_set", of),
        Some(Ty::Named("deque", _)) => ".to_deque",
        Some(Ty::Named("BinaryHeap", _)) => ".to_binary_heap",
        Some(Ty::Named("result", [Ty::Vec(_) | Ty::Named("_", _), _])) => ".all_ok",
        Some(Ty::Named("option", [Ty::Vec(_) | Ty::Named("_", _)])) => ".all_some",
        // `.collect::<Result<HashMap<_, _>, _>>()`: what all of them make, if none went wrong.
        Some(Ty::Named(kind @ ("result" | "option"), [inside, ..])) => {
            let span = list.span;
            let all = if kind == "result" {
                ".all_ok"
            } else {
                ".all_some"
            };
            let new = |kind, val: &str, kids| Node::new(kind, val, kids).at(span);
            let made = collected(new(Kind::Var, "all", vec![]), Some(*inside));
            let body = new(Kind::Block, "", vec![made]);
            let make = new(Kind::Lambda, "", vec![new(Kind::Bind, "all", vec![]), body]);
            return call(".map", vec![call(all, vec![list]), make]);
        }
        // `let ((a, b), c): ((Vec<_>, Vec<_>), Vec<_>) = ..unzip()`
        Some(ty) if ty.tuple_parts().is_some_and(|parts| parts.len() == 2) => {
            let span = list.span;
            let apart = call(".unzip", vec![list]).at(span);
            return match two_kinds("unzip", &[], to) {
                Some(kinds) => into_two(apart, kinds),
                None => apart,
            };
        }
        // What comes out of a function for lists is one already.
        Some(Ty::Vec(of)) if is_other(&list) => &super::said::making(".to_vec", &[*of]),
        _ if is_other(&list) || is_new_entry(&list) => ".to_vec",
        _ => return list,
    };
    call(to, vec![list])
}

/// Whether a chain of calls starts with something that gives its values one by one, for all
/// that can be seen. `has_own` is whether the program has such types itself.
pub(super) fn is_lazy(n: &Node, has_own: bool) -> bool {
    const SOURCES: [&str; 4] = [
        "std::iter::from_fn",
        "std::iter::successors",
        "std::iter::repeat",
        "std::iter::repeat_with",
    ];
    const ONE_BY_ONE: [&str; 5] = [
        ".cycle",
        ".by_ref",
        ".scan",
        ".inspect",
        crate::ast::ONE_BY_ONE,
    ];
    match n.kind {
        Kind::Range => n.val == "a..",
        Kind::Call if SOURCES.contains(&&*n.val) || ONE_BY_ONE.contains(&&*n.val) => true,
        Kind::Call if n.val.starts_with('.') => {
            let mut kids = n.kids.iter();
            kids.next().is_some_and(|k| is_lazy(k, has_own))
                || matches!(&*n.val, ".zip" | ".chain") && kids.any(|k| is_lazy(k, has_own))
        }
        Kind::Call | Kind::Var | Kind::Field | Kind::Ref | Kind::StructLit => has_own,
        _ => false,
    }
}

/// Whether a function of the program is called for the values of a chain.
pub(super) fn has_function(n: &Node) -> bool {
    n.kind == Kind::Call
        && n.val.starts_with('.')
        && (n.kids[1..].iter().any(|k| k.kind == Kind::Lambda)
            || calls_each(&n.val) && n.kids.len() == 2 && n.kids[1].kind != Kind::Int
            || has_function(&n.kids[0]))
}

/// Whether what is given to a function is one that is called for each value: it can be there by
/// its name, as in `list.map(double)`.
fn calls_each(function: &str) -> bool {
    let known = [
        ".map",
        ".filter",
        ".filter_map",
        ".flat_map",
        ".take_while",
        ".skip_while",
        ".map_while",
        ".inspect",
    ];
    known.contains(&function)
}

/// The value that a lambda with this body gives, unless there are several.
pub(super) fn last_value(body: &mut Node) -> Option<&mut Node> {
    let last = body.kids.last_mut()?;
    match last.kind {
        Kind::Return | Kind::ExprStmt => last.kids.first_mut(),
        _ => Some(last),
    }
    .filter(|v| v.kind == Kind::Call)
}

/// Whether the last call makes a list of a text, which no type of a program would do under
/// these names.
pub(super) fn is_list(n: &Node) -> bool {
    let known = [
        ".chars",
        ".char_indices",
        ".bytes",
        ".words",
        ".lines",
        ".split",
        ".splitn",
        ".split_whitespace",
    ];
    n.kind == Kind::Call && known.contains(&n.val.as_str())
}

/// Whether a chain of calls starts with a value of a type of the program.
pub(super) fn is_made(n: &Node) -> bool {
    let is_type = |name: &str| name.split("::").any(|p| p.starts_with(char::is_uppercase));
    match n.kind {
        Kind::StructLit => is_type(&n.val),
        Kind::Call if n.val.starts_with('.') => n.kids.first().is_some_and(is_made),
        Kind::Call => is_type(&n.val),
        _ => false,
    }
}

/// Functions that give what is in something, or a place in it.
const OPENS: [&str; 18] = [
    "unwrap",
    "expect",
    "unwrap_or",
    "unwrap_or_else",
    "unwrap_or_default",
    "unwrap_unchecked",
    "borrow",
    "borrow_mut",
    "lock",
    "read",
    "write",
    "get_mut",
    "or_default",
    "or_insert",
    "or_insert_with",
    "get_or_insert_with",
    "as_ref",
    "to_owned",
];

/// Whether the value need not be a list, although a loop can go over it.
fn is_other(n: &Node) -> bool {
    let keeps = [
        ".rev",
        ".step_by",
        // `HashSet::from(..)` and the like
        ".to_set",
        ".to_btree_set",
        ".to_map",
        ".to_btree_map",
        ".to_deque",
        ".to_binary_heap",
        ".union",
        ".intersection",
        ".difference",
        ".symmetric_difference",
    ];
    match n.kind {
        Kind::Range | Kind::Var | Kind::Field | Kind::Index => true,
        // `(&a | &b).into_iter()` for two sets
        Kind::Binary => matches!(&*n.val, "|" | "&" | "-" | "^"),
        Kind::Call if matches!(&*n.val, ".rev" | ".step_by" | ".clone") => is_other(&n.kids[0]),
        // What a function of the program gives can be a range or a set.
        Kind::Call if !n.val.starts_with('.') => true,
        // What was inside of something can be anything.
        Kind::Call => {
            keeps.contains(&n.val.as_str()) || OPENS.contains(&n.val.trim_start_matches('.'))
        }
        Kind::Try | Kind::If | Kind::Match | Kind::Block => true,
        Kind::Ref => is_other(&n.kids[0]),
        _ => false,
    }
}

/// The type of a value that is kept somewhere: `vec<&str>` holds the strings themselves.
pub(super) fn kept(ty: Ty) -> Ty {
    match ty {
        Ty::Ref(t, false) => kept(*t),
        Ty::Slice(e, false) => Ty::Vec(e),
        _ => ty,
    }
}

/// The type with a `vec` for each `[T; N]` in it: an array lies in the frame of the function
/// that declares it, so one that is kept elsewhere or handed over is a list.
pub(super) fn on_the_heap(ty: Ty) -> Ty {
    ty.map(&mut |t| match t {
        Ty::Arr(elem, _) => Some(Ty::Vec(on_the_heap(*elem).leak())),
        _ => None,
    })
}

/// The type of a constant or a variable: an array has plain values in it, so one of texts or
/// of other arrays is a list.
pub(super) fn array_or_list(ty: Ty) -> Ty {
    match ty {
        Ty::Arr(elem, count) => match on_the_heap(*elem) {
            own @ (Ty::Vec(_) | Ty::String | Ty::Dyn(..)) => Ty::Vec(own.leak()),
            _ => Ty::Arr(elem, count),
        },
        Ty::Named(name, _) if crate::types::is_tuple(name) => on_the_heap(ty),
        other => other,
    }
}

/// `&x` as the value of a variable that gets others later: a copy, since a borrow stays
/// with one place.
pub(super) fn copied(n: Node) -> Node {
    match n.kind {
        // A part of a list or of a text is a copy already.
        Kind::Ref if n.val == "&" && super::changes::is_part(&n.kids[0]) => looked_at(n),
        Kind::Ref if crate::ast::is_empty_part(&n) => looked_at(n),
        Kind::Ref if n.val == "&" => {
            let span = n.span;
            call("clone", n.kids).at(span)
        }
        _ => n,
    }
}

/// `&mut m[k]`, which adds the entry if there is none.
pub(super) fn is_new_entry(n: &Node) -> bool {
    n.kind == Kind::Ref
        && n.val == "&mut"
        && n.kids[0].kind == Kind::Index
        && !changes::is_part(&n.kids[0])
}

/// Whether it is the place of an entry of a map: `m.entry(k).or_insert(value)`.
pub(super) fn gives_entry(n: &Node) -> bool {
    let gives = [
        ".or_insert",
        ".or_insert_with",
        ".modify_or_insert",
        ".modify_or_insert_with",
        ".modify_then_insert",
    ];
    is_new_entry(n) || n.kind == Kind::Call && gives.contains(&&*n.val)
}

fn has_call(n: &Node) -> bool {
    n.kind == Kind::Call || n.kids.iter().any(has_call)
}

/// A key, an index or an operand: `m[&k]` is `m[k]`.
pub(super) fn looked_at(mut n: Node) -> Node {
    while n.kind == Kind::Ref && n.val == "&" {
        n = n.kids.swap_remove(0);
    }
    n
}

impl Parser {
    /// `&`, `&mut` or `ref` before a name in a pattern. It says nothing here: a borrowed
    /// variable stands for the value. With `ref mut` the whole value is lent instead.
    pub(super) fn skip_borrow(&mut self) -> R<()> {
        loop {
            let is_ref = self.is_word("ref") && matches!(self.peek2(), T::Ident(_) | T::Mut);
            match self.peek() {
                T::Amp | T::AndAnd => {}
                _ if is_ref => {}
                _ => return Ok(()),
            }
            self.bump()?;
            let changes = self.eat(&T::Mut)? && is_ref;
            self.refs += usize::from(is_ref);
            // `ref` leaves the value where it is, which shows if it has a function `drop`.
            if changes || is_ref && self.beside.ends {
                self.lends = Some(changes || self.lends == Some(true));
            }
        }
    }

    /// `::<A, B>` after the name of a function or a type.
    pub(super) fn turbofish(&mut self) -> R<Vec<Ty>> {
        let third = self.toks.get(self.pos + 2).map(|t| &t.t);
        let is_one = *self.peek() == T::Colon && *self.peek2() == T::Colon && third == Some(&T::Lt);
        if !is_one {
            return Ok(Vec::new());
        }
        for _ in 0..3 {
            self.bump()?;
        }
        self.type_args()
    }

    /// `use std::..;`, which there is no need for: a program sees all of the library.
    /// What was said about one, or inside of it, goes to what comes next.
    pub(super) fn skip_imports(&mut self) -> R<()> {
        let mut said = Vec::new();
        self.skip_all_imports(&mut said)?;
        let next = &mut self.toks[self.pos].comments;
        next.splice(0..0, said);
        Ok(())
    }

    fn skip_all_imports(&mut self, said: &mut Vec<crate::lexer::Comment>) -> R<()> {
        loop {
            let of_rust = |w: &str| {
                let known = [
                    "std",
                    "core",
                    "alloc",
                    "self",
                    "super",
                    "crate",
                    "serde",
                    "serde_json",
                ];
                let mut parts = w.split("::");
                known.contains(&parts.next().unwrap_or_default())
                    || self
                        .opened
                        .values()
                        .any(|v| v.rsplit_once("::").is_some_and(|(of, _)| of == w))
            };
            let is_import =
                self.is_word("use") && matches!(self.peek2(), T::Ident(w) if of_rust(w));
            // A type with another name was read before everything else.
            let is_alias = |i: usize| {
                let at = |k: usize| self.toks.get(self.pos + i + k).map(|t| &t.t);
                matches!((at(0), at(1)), (Some(T::Ident(w)), Some(T::Ident(name)))
                    if w == "type" && self.aliases.contains_key(name))
            };
            if !is_import && !is_alias(0) && !(self.is_word("pub") && is_alias(1)) {
                return Ok(());
            }
            // `type Pair = [i64; 2];` has a semicolon inside.
            let mut open = 0;
            loop {
                if let T::Ident(word) = self.peek() {
                    let word = word.clone();
                    self.note_import(&word);
                }
                said.append(&mut self.toks[self.pos].comments);
                match self.bump()?.0 {
                    T::LBracket => open += 1,
                    T::RBracket => open -= 1,
                    T::Semi if open == 0 => break,
                    T::Eof => break,
                    _ => {}
                }
            }
        }
    }

    /// Reads every `type Name = ..;` of the file. Such a name stands for the type wherever it
    /// is written; one that cannot be read is left for the errors.
    pub(super) fn read_aliases(&mut self) {
        let is_type = |t: &crate::lexer::Token| matches!(&t.t, T::Ident(w) if w == "type");
        let starts: Vec<usize> = (0..self.toks.len().saturating_sub(2))
            .filter(|i| is_type(&self.toks[*i]) && matches!(self.toks[i + 1].t, T::Ident(_)))
            .filter(|i| matches!(self.toks[i + 2].t, T::Assign | T::Lt))
            .collect();
        let of_impls = match starts.is_empty() {
            true => Vec::new(),
            false => self.types_of_impls(),
        };
        let starts: Vec<usize> = starts
            .into_iter()
            .filter(|i| !of_impls.contains(i))
            .collect();
        // One can be made of others that come after it.
        for _ in 0..starts.len().min(3) {
            for &start in &starts {
                let toks = self.toks[start + 1..].to_vec();
                let mut p = Parser::new(toks, self.file);
                p.aliases = self.aliases.clone();
                p.aliased_arrays = self.aliased_arrays.clone();
                p.counts = self.counts.clone();
                p.defaults = self.defaults.clone();
                if let Ok((name, params, ty)) = p.alias() {
                    let is_array = |t: Ty| matches!(t, Ty::Arr(..));
                    let written = p.written.filter(|ty| ty.any(&mut |t| is_array(t)));
                    if let Some(written) = written {
                        let written = super::entries::with_lengths(written, super::entries::NAMED);
                        let own = (params.clone(), written);
                        self.aliased_arrays.insert(name.clone(), own);
                    }
                    self.aliases.insert(name, (params, ty));
                }
            }
        }
    }

    /// `Name<T> = type;`
    pub(super) fn alias(&mut self) -> R<(String, Vec<String>, Ty)> {
        let (name, _, _) = self.ident("a type name")?;
        let mut params = Vec::new();
        if self.eat(&T::Lt)? {
            self.list(&T::Gt, |p| {
                if !p.skip_lifetime()? {
                    let is_number = p.eat(&T::Const)?;
                    params.push(p.ident("a type parameter")?.0);
                    if is_number && p.eat(&T::Colon)? {
                        p.type_value()?;
                    }
                    if p.eat(&T::Assign)? && p.number_arg()?.is_none() {
                        p.type_value()?;
                    }
                }
                Ok(())
            })?;
        }
        self.expect(T::Assign)?;
        let node = self.kept_type()?;
        self.expect(T::Semi)?;
        Ok((name, params, node.ty.get().unwrap_or(Ty::Unit)))
    }

    /// The type that `name<args>` was declared to stand for.
    pub(super) fn aliased(&self, name: &str, args: &[Ty]) -> Option<Ty> {
        let written = self.aliased_arrays.get(name);
        let (params, ty) = written.or_else(|| self.aliases.get(name))?;
        if params.len() != args.len() {
            return None;
        }
        let is = |of: &str| Some(args[params.iter().position(|p| p == of)?]);
        Some(ty.map(&mut |t| match t {
            Ty::Named(name, []) => match name.split_once("::") {
                // `<E as Entity>::Id`
                Some((of, own)) => Some(self.type_given(is(of)?, own)),
                None => is(name),
            },
            _ => None,
        }))
    }

    /// Whether a variable declared here is asked something that takes only some of its
    /// values, as in `it.any(..)`, after which the rest is still to come.
    pub(super) fn is_asked_in_part(&self, name: &str) -> bool {
        let asks = |t: &T| {
            let method = match t {
                T::Ident(w) => w.strip_prefix(name).and_then(|rest| rest.strip_prefix('.')),
                _ => None,
            };
            method.is_some_and(|m| taking(m, 2) != m || stops(m))
        };
        let rest = &self.toks[self.pos..];
        let end = rest.iter().position(|t| t.t == T::Fn).unwrap_or(rest.len());
        let mut pairs = rest[..end].windows(2);
        pairs.any(|w| asks(&w[0].t) && w[1].t == T::LParen)
    }

    /// Whether the variable `name` gives its values one by one here.
    pub(super) fn is_asked(&self, name: &str) -> bool {
        let mut known = self.one_by_one.iter().rev();
        known.any(|(asked, until)| asked == name && self.pos < *until)
    }

    /// Whether a variable declared here is asked for one value after the other, as in
    /// `it.next()`, so that it has to be a deque.
    pub(super) fn is_iterated(&self, name: &str) -> bool {
        let asks = |t: &T| {
            matches!(t, T::Ident(w)
                if w.strip_prefix(name).is_some_and(|rest| rest == ".next" || rest == ".by_ref"))
        };
        let rest = &self.toks[self.pos..];
        let end = rest.iter().position(|t| t.t == T::Fn).unwrap_or(rest.len());
        // `(&mut it).take(2)` asks for the next ones as well.
        let is_lent = |w: &[crate::lexer::Token]| {
            let is_it = matches!(
                (&w[0].t, &w[1].t, &w[2].t, &w[3].t, &w[4].t, &w[5].t),
                (T::LParen, T::Amp, T::Mut, T::Ident(n), T::RParen, T::Dot) if n == name
            );
            let has_argument = w[7].t == T::LParen && w[8].t != T::RParen;
            is_it
                && match &w[6].t {
                    T::Ident(f) if TAKES_ONE.contains(&f.as_str()) => has_argument,
                    T::Ident(f) => TAKES_NONE.contains(&f.as_str()),
                    _ => false,
                }
        };
        // `input.by_ref().lines()` is about something that is read from.
        let reads = |after: &[crate::lexer::Token]| {
            let (dot, function) = (after.get(3).map(|t| &t.t), after.get(4).map(|t| &t.t));
            dot == Some(&T::Dot)
                && matches!(function, Some(T::Ident(f)) if f == "lines" || f.starts_with("read"))
        };
        // A field can be called `next` as well.
        rest[..end]
            .windows(2)
            .enumerate()
            .any(|(i, w)| asks(&w[0].t) && w[1].t == T::LParen && !reads(&rest[i..end]))
            || (0..end.saturating_sub(8)).any(|i| {
                // The arguments of a call have parentheses as well.
                let before = (self.pos + i).checked_sub(1).map(|at| &self.toks[at].t);
                let is_call = matches!(
                    before,
                    Some(T::Ident(_) | T::RParen | T::RBracket | T::Gt | T::Bang)
                );
                !is_call && is_lent(&rest[i..i + 9])
            })
    }

    /// Whether what follows only asks a variable for its length and for single elements, which
    /// a string gives like a list of its bytes.
    pub(super) fn is_only_indexed(&self, name: &str) -> bool {
        let rest: Vec<&T> = self.toks[self.pos..]
            .iter()
            .map(|t| &t.t)
            .take_while(|t| **t != T::Fn)
            .collect();
        let is_element = |from: usize| {
            let mut depth = 0;
            for t in &rest[from..] {
                match t {
                    T::LBracket | T::LParen => depth += 1,
                    T::RBracket | T::RParen => depth -= 1,
                    T::DotDot | T::DotDotEq if depth == 1 => return false,
                    _ => {}
                }
                if depth == 0 {
                    return true;
                }
            }
            false
        };
        rest.iter().enumerate().all(|(i, t)| {
            // A text that shows the variable between `{` and `}` may show all of it.
            if let T::Str(text) = t {
                return !text.contains(&format!("{{{name}"));
            }
            let T::Ident(word) = t else {
                return true;
            };
            match word.strip_prefix(name) {
                Some("") => rest.get(i + 1) == Some(&&T::LBracket) && is_element(i + 1),
                Some(".len" | ".is_empty") => true,
                Some(asked) => !asked.starts_with('.'),
                None => true,
            }
        })
    }

    /// What `.collect()` makes, by the type of the variable or the result it goes to, when it
    /// is the last thing that is done.
    pub(super) fn wanted_here(&self) -> Option<Ty> {
        match self.peek() {
            T::Semi => self.wanted,
            T::RBrace => self.returned,
            _ => None,
        }
    }
}
