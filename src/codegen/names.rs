//! Which calls are not ordinary calls: the ones the runtime stubs answer, the
//! ones the prelude implements, and the ones expanded in place.

use crate::asm::Rt;
use crate::ast::{Kind, Node};

/// The runtime routine a call to `name` goes to, if it is one. These take their
/// arguments on the stack, like the stubs themselves expect.
pub(super) fn runtime_routine(name: &str) -> Option<Rt> {
    match name {
        "print" => Some(Rt::Print),
        "print_text" => Some(Rt::PrintText),
        "__map" => Some(Rt::Map),
        "__unmap" => Some(Rt::Unmap),
        "__heap" => Some(Rt::Heap),
        _ => None,
    }
}

/// The prelude function a builtin of the language is implemented by.
pub(super) fn prelude_name(name: &str) -> Option<&'static str> {
    match name {
        "vec_new" => Some("__vec_new"),
        "vec_push" => Some("__vec_push"),
        "string_new" => Some("__string_new"),
        "string_from" => Some("__string_from"),
        "string_push" => Some("__string_push"),
        "string_append" => Some("__string_append"),
        "heap_live" => Some("__heap_live"),
        _ => None,
    }
}

/// Calls expanded in place, with no call instruction: they use only `rax`,
/// `rcx` and `rdx`, so the argument registers survive them.
fn is_inline(name: &str) -> bool {
    matches!(
        name,
        "len" | "byte_at" | "__peek" | "__poke" | "__peek8" | "__poke8"
    )
}

/// Whether evaluating the expression makes a call that would overwrite the
/// argument registers.
pub(super) fn contains_call(n: &Node) -> bool {
    (n.kind == Kind::Call && !is_inline(&n.val)) || n.kids.iter().any(contains_call)
}
