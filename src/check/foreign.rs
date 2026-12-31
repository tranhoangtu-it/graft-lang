//! Names from other languages, with what they are called here. Whoever writes
//! Graft for the first time knows the others better, and a precise answer to a
//! familiar slip saves a round.

use crate::ast::{Kind, Node};
use crate::defs::last_part;
use crate::types::Ty;

/// The type `name<args>` stands for in other languages.
fn known_type(name: &str, args: &[Ty]) -> Option<Ty> {
    let arg = |i: usize| args.get(i).copied();
    Some(match name {
        "usize" | "isize" | "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "int" | "Int"
        | "integer" | "long" | "byte" | "char" | "rune" | "uint" | "number" => Ty::I64,
        "float" | "Float" | "double" | "float64" => Ty::F64,
        "boolean" | "Bool" | "Boolean" => Ty::Bool,
        "void" | "None" | "Unit" => Ty::Unit,
        "String" | "str" | "text" => Ty::String,
        "Vec" | "list" | "List" | "Array" | "array" | "VecDeque" => Ty::Vec(arg(0)?.leak()),
        "Option" | "Optional" => Ty::with_args("option", &[arg(0)?]),
        "Result" => {
            let error = arg(1).unwrap_or(Ty::String);
            Ty::with_args("result", &[arg(0)?, error])
        }
        "HashMap" | "BTreeMap" | "Map" | "dict" | "Dict" => {
            Ty::with_args("map", &[arg(0)?, arg(1)?])
        }
        "HashSet" | "BTreeSet" | "Set" | "set" => Ty::with_args("map", &[arg(0)?, Ty::Bool]),
        "Box" | "Rc" => arg(0)?,
        "Arc" => Ty::with_args("arc", &[arg(0)?]),
        _ => return None,
    })
}

/// The spelling of `ty` with every type of another language replaced, when `name`
/// is one.
pub(super) fn type_name(ty: Ty, name: &str) -> Option<String> {
    fn replace(t: Ty) -> Option<Ty> {
        let Ty::Named(name, args) = t else {
            return None;
        };
        let args: Vec<Ty> = args.iter().map(|a| a.map(&mut replace)).collect();
        known_type(name, &args).or_else(|| Some(Ty::with_args(name, &args)))
    }
    let Ty::Named(..) = Ty::named(name) else {
        return None;
    };
    known_type(name, &[Ty::I64, Ty::I64])?;
    Some(ty.map(&mut replace).name())
}

/// A variant under the name it has elsewhere.
pub(super) fn variant(name: &str) -> Option<&'static str> {
    Some(match name {
        "None" | "null" | "NULL" | "nil" | "nullptr" | "Option::None" => "none",
        "Some" | "Option::Some" => "some",
        "Ok" | "Result::Ok" => "ok",
        "Err" | "Result::Err" => "err",
        _ => return None,
    })
}

/// A value under the name it has elsewhere.
pub(super) fn variable(name: &str) -> Option<Node> {
    let named = |name: &str| Node::new(Kind::Var, name, vec![]);
    let truth = |value: &str| Node::new(Kind::Bool, value, vec![]);
    let short = name.rsplit("consts::").next().unwrap_or(name);
    Some(match short {
        "True" | "TRUE" => truth("true"),
        "False" | "FALSE" => truth("false"),
        "f64::NEG_INFINITY" => Node::new(Kind::Unary, "-", vec![named("f64::INFINITY")]),
        "PI" | "math::PI" | "math.pi" | "Math.PI" | "M_PI" => named("f64::PI"),
        "math::E" | "math.e" | "Math.E" => named("f64::E"),
        "f64::MAX_VALUE" => named("f64::MAX"),
        "i64::MAX_VALUE" | "INT_MAX" | "i32::MAX" | "u64::MAX" => named("i64::MAX"),
        "usize::MAX" => named("u64::MAX"),
        "i64::MIN_VALUE" | "INT_MIN" | "i32::MIN" => named("i64::MIN"),
        _ => return None,
    })
}

/// The function that does the same as `name` of Rust, for a call with `count` arguments.
/// It is as good as another name for it.
pub(super) fn same(name: &str, count: usize, is_method: bool) -> Option<&'static str> {
    Some(match (name, count) {
        ("push_str" | "extend" | "extend_from_slice", 2) => "append",
        ("contains_key", 2) => "contains",
        ("split_whitespace", 1) => "words",
        ("to_uppercase", 1) => "to_upper",
        ("to_lowercase", 1) => "to_lower",
        ("powf", 2) => "pow",
        ("sort_unstable", 1) => "sort",
        ("sort_unstable_by", 2) => "sort_by",
        ("sort_unstable_by_key", 2) => "sort_by_key",
        ("is_alphabetic", 1) => "is_letter",
        ("into_keys", 1) => "keys",
        ("into_values", 1) => "values",
        ("nth", 2) => "get",
        ("count", 1) => "len",
        ("to_owned", 1) => "clone",
        ("ok", 1) if is_method => "ok_value",
        ("err", 1) if is_method => "err_value",
        _ => return None,
    })
}

/// Functions of Rust that are not there under any name. One that is called nearly the same does
/// something else, so it is no more than a guess that it was meant.
pub(super) fn is_of_rust(name: &str) -> bool {
    if name.ends_with("_mut") {
        return true;
    }
    const KNOWN: [&str; 24] = [
        "array_chunks",
        "array_windows",
        "as_ptr",
        "borrow",
        "borrow_mut",
        "capacity",
        "copy_from_slice",
        "extract_if",
        "first_chunk",
        "get_many_mut",
        "max_by_partial_cmp",
        "next_back",
        "next_chunk",
        "partition_in_place",
        "rchunks_exact",
        "rsplit_mut",
        "split_at_mut",
        "split_first_mut",
        "split_last_mut",
        "split_mut",
        "strong_count",
        "swap_with_slice",
        "trim_ascii",
        "weak_count",
    ];
    KNOWN.contains(&name)
}

/// What to do without a function that has to do with going on after a panic, or doing something
/// before the program ends with one.
pub(super) fn after_panic(name: &str) -> Option<&'static str> {
    let (module, function) = name.rsplit_once("::")?;
    if last_part(module) != "panic" {
        return None;
    }
    Some(match function {
        "catch_unwind" | "resume_unwind" | "AssertUnwindSafe" => "a panic ends the whole program here, so nothing can catch one; let the function give a `Result` and look at that, or run what may fail as a program of its own with `Command`",
        "set_hook" | "take_hook" | "panic_any" => "a panic writes its message to the error output and ends the program here, and nothing runs in between; print what there is to say and call `std::process::exit` instead",
        _ => return None,
    })
}

/// What to do without a function that changes elements where they are.
pub(super) fn without(name: &str) -> Option<&'static str> {
    Some(match name {
        "iter_mut" => crate::parser::ONLY_THERE,
        "values_mut" => "the values of a map are changed in a loop: `for v in map.values_mut() { .. }`",
        "size_hint" => "`len` says how many there are in a list",
        "downcast_ref" | "downcast_mut" | "downcast" => "a `Box<dyn Error>` keeps the texts of an error here and not what it was; return an `enum` of the errors, and `match` tells which one it is",
        "fuse" => "a list gives nothing more after its end, so it can be left out there",
        "eq" | "ne" | "lt" | "le" | "gt" | "ge" => "make a list of each side with `.collect::<Vec<_>>()` and compare the two with an operator, as in `a == b`",
        "chunks_mut" | "chunks_exact_mut" => "go through the positions where a part starts, `for i in (0..v.len()).step_by(n)`, and change `v[i]` and those after it",
        "split_at_mut" | "split_first_mut" | "split_last_mut" => "a list is lent as a whole; hand the list on with the positions a part goes from and to, or a copy of the part",
        _ => return None,
    })
}

/// What to say of a function that gives the value it is called on.
pub(crate) const ITSELF: &str = "the value itself does";

/// What to write for a call of a function that has another name here, and why.
pub(super) fn call(n: &Node, name: &str) -> Option<(Node, &'static str)> {
    let method = n.val.starts_with('.');
    let renamed = |new: &str| {
        let mut m = n.clone();
        m.val = if method {
            format!(".{new}")
        } else {
            new.to_string()
        };
        m
    };
    if let Some(v) = variant(name) {
        return Some((renamed(v), "constructors are lower-case here"));
    }
    let empty = |kind: Kind| Node::new(kind, "", vec![]);
    let one = n.kids.len() == 1;
    Some(match name {
        "println" | "printf" | "console.log" | "puts" | "fmt::Println" => {
            (renamed("print"), "`print` ends the line")
        }
        "eprintln" => (renamed("eprint"), "`eprint` ends the line"),
        "str" | "String::from" | "itoa" | "string_from" | "repr" if one => (
            renamed("to_string"),
            "`to_string` makes a string of any value",
        ),
        "vec_new" | "Vec::new" | "vec::new" | "Vec::with_capacity" | "new_vec" => {
            (empty(Kind::ArrayLit), "an empty `vec` is `[]`")
        }
        "string_new" | "String::new" | "string::new" | "new_string" => {
            (empty(Kind::Str), "an empty string is `\"\"`")
        }
        "HashMap::new" | "BTreeMap::new" | "map::new" | "Map::new" | "map_new" | "dict"
        | "HashSet::new" => (
            Node::new(Kind::Call, "new_map", vec![]),
            "an empty `map` is `new_map()`",
        ),
        "vec_push" | "string_push" => (
            renamed("push"),
            "`push` changes its first argument in place: `push(&mut v, x)`",
        ),
        "string_append" | "concat" => (
            renamed("append"),
            "`append` adds one string or `vec` to another in place",
        ),
        "size" | "length" | "strlen" | "count" if one => (renamed("len"), "the length is `len`"),
        "byte_at" | "char_at" | "charAt" | "get_unchecked" if n.kids.len() == 2 => (
            Node::new(Kind::Index, "", vec![peeled(&n.kids[0]), n.kids[1].clone()]),
            "a byte of a string is `s[i]`",
        ),
        // A list gives copies of its elements, so a change of one would be lost.
        "iter_mut" | "values_mut" | "chunks_mut" => return None,
        "iter" | "into_iter" | "as_str" | "as_ref" | "as_mut" | "as_slice" | "as_bytes"
        | "bytes" | "borrow" | "into" | "collect" | "copied" | "cloned" | "deref"
            if one =>
        {
            (peeled(&n.kids[0]), ITSELF)
        }
        "to_owned" | "to_vec" | "copy" | "deepcopy" if one => {
            (renamed("clone"), "a copy is made by `clone`")
        }
        "exit" | "process::exit" | "std::process::exit" if one => {
            (renamed("exit"), "a program ends early with `exit(code)`")
        }
        "abort" if n.kids.is_empty() => {
            let failed = vec![Node::new(Kind::Int, "1", vec![])];
            let exit = Node::new(Kind::Call, "exit", failed);
            (exit, "a program ends early with `exit(code)`")
        }
        "contains_key" | "has" | "includes" | "has_key" => (
            renamed("contains"),
            "`contains` works for strings, `vec`s and `map`s",
        ),
        "to_uppercase" | "toUpperCase" | "upper" => (renamed("to_upper"), "it is `to_upper`"),
        "to_lowercase" | "toLowerCase" | "lower" => (renamed("to_lower"), "it is `to_lower`"),
        "powf" | "powi" | "math::pow" => (renamed("pow"), "it is `pow`"),
        "log" | "math::log" if one => (renamed("ln"), "the natural logarithm is `ln`"),
        "fabs" if one => (renamed("abs"), "it is `abs`"),
        "strip" => (renamed("trim"), "it is `trim`"),
        "isalpha"
        | "isAlpha"
        | "is_alpha"
        | "is_alphabetic"
        | "is_ascii_alphabetic"
        | "isLetter"
            if one =>
        {
            (renamed("is_letter"), "it is `is_letter`")
        }
        "isdigit" | "isDigit" | "isnumeric" | "is_numeric" | "is_ascii_digit" if one => {
            (renamed("is_digit"), "it is `is_digit`")
        }
        "isspace" | "isSpace" | "is_whitespace" | "is_ascii_whitespace" if one => {
            (renamed("is_space"), "it is `is_space`")
        }
        // The argument stands there twice then, so it may do nothing but give its value.
        "isalnum" | "is_alnum" | "is_alphanumeric" | "is_ascii_alphanumeric"
            if one && peeled(&n.kids[0]).kind == Kind::Var =>
        {
            let either = vec![renamed("is_letter"), renamed("is_digit")];
            let both = Node::new(Kind::Binary, "||", either);
            (both, "there are `is_letter` and `is_digit`")
        }
        "ord" if one => {
            let codes = Node::new(Kind::Call, "codes", n.kids.clone());
            let first = Node::new(Kind::Int, "0", vec![]);
            let code = Node::new(Kind::Index, "", vec![codes, first]);
            (code, "`codes` gives the numbers of the characters")
        }
        "ljust" | "padEnd" | "pad_right" => (renamed("pad_end"), "it is `pad_end`"),
        "rjust" | "padStart" | "pad_left" => (renamed("pad_start"), "it is `pad_start`"),
        "startswith" | "startsWith" | "has_prefix" => {
            (renamed("starts_with"), "it is `starts_with`")
        }
        "endswith" | "endsWith" | "has_suffix" => (renamed("ends_with"), "it is `ends_with`"),
        "indexOf" | "position" | "find" => (
            renamed("index_of"),
            "`index_of` gives the first position as an `option`",
        ),
        _ => return None,
    })
}

/// An argument without its `&`.
/// `&mut n`
pub(super) fn lent(n: &Node) -> Node {
    Node::new(Kind::Ref, "&mut", vec![peeled(n)])
}

pub(super) fn peeled(n: &Node) -> Node {
    if n.kind == Kind::Ref {
        n.kids[0].clone()
    } else {
        n.clone()
    }
}
