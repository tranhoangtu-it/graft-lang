//! The functions the language provides, and the ones only the runtime may use.

use std::collections::HashMap;

use crate::check::Sig;
use crate::types::Ty;

/// Functions the language provides. User functions cannot reuse these names.
pub const BUILTINS: &[&str] = &[
    "print",
    "print_text",
    "len",
    "byte_at",
    "vec_new",
    "vec_push",
    "string_new",
    "string_from",
    "string_push",
    "string_append",
    "heap_live",
];

/// Names that start with this belong to the runtime: only the prelude may
/// define or call them.
pub const RESERVED_PREFIX: &str = "__";

pub fn is_builtin(name: &str) -> bool {
    BUILTINS.contains(&name) || name.starts_with(RESERVED_PREFIX)
}

/// Whether argument `arg` of the builtin `name` only looks at a vec or string
/// variable instead of taking it over, so the variable stays usable.
pub fn only_looks(name: &str, arg: usize) -> bool {
    matches!(
        (name, arg),
        ("len" | "byte_at" | "print_text", 0) | ("string_append", 1)
    )
}

/// Enters the signature of every builtin, and of the raw memory operations the
/// prelude builds the heap from, in `fns`.
pub(crate) fn register(fns: &mut HashMap<String, Sig>) {
    let builtin = |params: Vec<Ty>, ret: Ty, io: bool| Sig {
        params,
        ret,
        effects: if io { vec!["io".to_string()] } else { vec![] },
    };
    let table = [
        ("print", vec![Ty::I64], Ty::Unit, true),
        ("print_text", vec![Ty::Reader], Ty::Unit, true),
        ("len", vec![Ty::Seq], Ty::I64, false),
        ("byte_at", vec![Ty::Reader, Ty::I64], Ty::I64, false),
        ("vec_new", vec![], Ty::Vec, false),
        ("vec_push", vec![Ty::Vec, Ty::I64], Ty::Vec, false),
        ("string_new", vec![], Ty::String, false),
        ("string_from", vec![Ty::Text], Ty::String, false),
        ("string_push", vec![Ty::String, Ty::I64], Ty::String, false),
        (
            "string_append",
            vec![Ty::String, Ty::Reader],
            Ty::String,
            false,
        ),
        ("heap_live", vec![], Ty::I64, false),
        // What the prelude builds the heap from: raw memory, and the pages under it.
        ("__peek", vec![Ty::I64], Ty::I64, false),
        ("__poke", vec![Ty::I64, Ty::I64], Ty::Unit, false),
        ("__peek8", vec![Ty::I64], Ty::I64, false),
        ("__poke8", vec![Ty::I64, Ty::I64], Ty::Unit, false),
        ("__map", vec![Ty::I64], Ty::I64, false),
        ("__unmap", vec![Ty::I64, Ty::I64], Ty::Unit, false),
        ("__heap", vec![], Ty::I64, false),
    ];
    for (name, params, ret, io) in table {
        fns.insert(name.to_string(), builtin(params, ret, io));
    }
}
