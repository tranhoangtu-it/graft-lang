//! What kind of number Rust has where the library has a plain one.
//!
//! Most functions of the library take and give an `i64` for every whole number, since the kind
//! makes no difference to what they do. For a number of which only its use says what it is read
//! as, it does: `10f64.powi(n)` reads an `i32`, `x.pow(n)` a `u32` and `list.get(n)` a `usize`,
//! and `n` in `x.count_ones() + n` is a `u32`.

use crate::types::{Ty, Whole, LEN, U64};

pub(super) const I32: Ty = Ty::Int(Whole::I32);
const U32: Ty = Ty::Int(Whole::U32);
pub(super) const U8: Ty = Ty::Int(Whole::U8);

/// What Rust takes where a function of the library takes an `i64`.
pub(super) enum Takes {
    Kind(Ty),
    /// Another one of the kind the function works on, as in `x.rem_euclid(y)`.
    Same,
    /// A position or a count, which is a `usize`.
    Position,
}

/// The module of a function of the library, and its name there.
fn parts(full: &str) -> (&str, &str) {
    let inside = full.strip_prefix("std::").unwrap_or(full);
    inside.rsplit_once("::").unwrap_or(("", inside))
}

/// Whether it is the module of a kind of whole numbers.
fn is_of_numbers(module: &str) -> bool {
    matches!(module, "i64" | "u128" | "i128" | "big") || Whole::of_name(module).is_some()
}

/// What the function called `full` takes as its argument `at`.
pub(super) fn taken(full: &str, at: usize) -> Takes {
    let (module, name) = parts(full);
    let is_exponent = ["pow", "shl", "shr", "rotate_"];
    match (module, name) {
        ("f64" | "f32", "powi") => Takes::Kind(I32),
        ("char", "from_digit" | "from_u32") => Takes::Kind(U32),
        ("range", "contains") => Takes::Same,
        // Rust has nothing like these: they take what they say.
        ("" | "DateTime" | "HttpResponse", _) => Takes::Kind(Ty::I64),
        _ if !is_of_numbers(module) => Takes::Position,
        (_, "pow_mod" | "mul_mod") => Takes::Same,
        (_, "from_str_radix" | "to_digit") if at == 1 => Takes::Kind(U32),
        // `size.checked_add_signed(by)`, which the library has for 64 bits.
        _ if at == 1 && name.ends_with("_signed") => Takes::Kind(Ty::I64),
        _ if is_exponent.iter().any(|part| name.contains(part)) => Takes::Kind(U32),
        _ => Takes::Same,
    }
}

/// Whether the function called `full` takes a count that says how far it goes at most. In Rust that
/// is often `usize::MAX`, for no limit, which no `i64` can be.
pub(crate) fn takes_limit(full: &str) -> bool {
    let (module, name) = parts(full);
    let of_parts = ["splitn", "rsplitn", "replacen"];
    let is_one = matches!(
        name,
        "take"
            | "skip"
            | "step_by"
            | "truncate"
            | "chunks"
            | "chunks_exact"
            | "rchunks"
            | "windows"
            | "resize"
            | "repeat"
    );
    !is_of_numbers(module) && (is_one || of_parts.iter().any(|part| name.starts_with(part)))
}

/// What kind the numbers are that the function called `full` gives, which the library says to be
/// of 64 bits, for a value of type `of`. `written` is the name at the call.
pub(super) fn given(full: &str, written: &str, of: Ty) -> Option<Ty> {
    let (module, name) = parts(full);
    if !is_of_numbers(module) {
        return None;
    }
    let is_distance = name == "abs_diff" || written == ".unsigned_abs";
    match name {
        "count_ones" | "count_zeros" | "leading_zeros" | "trailing_zeros" | "leading_ones"
        | "trailing_ones" | "ilog" | "ilog2" | "ilog10" | "to_digit" => Some(U32),
        _ if is_distance && of != LEN => Some(without_sign(of)),
        // Rust has nothing like these.
        "digits" | "factors" | "divisors" | "primes" => None,
        // Of a length, those without a sign say themselves what they give, see `stays_length`.
        _ => Some(of).filter(|of| of.is_whole() && (*of != LEN || module == "i64")),
    }
}

/// The kind of the same size that has no sign.
fn without_sign(of: Ty) -> Ty {
    match of {
        // `5i64` is one without a kind as well: its suffix says nothing new.
        Ty::I64 | Ty::Unkinded(_) => U64,
        Ty::Int(Whole::I32) => U32,
        Ty::Int(Whole::I16) => Ty::Int(Whole::U16),
        Ty::Int(Whole::I8) => U8,
        of => of,
    }
}
