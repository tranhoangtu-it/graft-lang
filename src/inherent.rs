//! What a number, a character or a truth value of Rust can do by itself. After a dot that comes
//! before what a trait of the program says about the same type:
//! `impl Float for f64 { fn sin(self) -> f64 { self.sin() } }` hands on to the `sin` of `f64`
//! and does not call itself.

use crate::types::{Ty, Whole, I128, U128};

// The names are those that the documentation of Rust 1.100 lists for each type, without what is
// not stable. Those the library here does not have are among them: taking the function of the
// trait for one would be another result than in Rust, or a call without an end.

const FLOATS: &str = "abs abs_sub acos acosh algebraic_add algebraic_div algebraic_mul \
    algebraic_rem algebraic_sub asin asinh atan atan2 atanh cbrt ceil clamp classify copysign cos \
    cosh div_euclid exp exp2 exp_m1 floor fract hypot is_finite is_infinite is_nan is_normal \
    is_sign_negative is_sign_positive is_subnormal ln ln_1p log log10 log2 max midpoint min \
    mul_add next_down next_up powf powi recip rem_euclid round round_ties_even signum sin sin_cos \
    sinh sqrt tan tanh to_be_bytes to_bits to_degrees to_int_unchecked to_le_bytes to_ne_bytes \
    to_radians trunc";

/// Of whole numbers with and without a sign.
const WHOLE: &str = "abs_diff checked_add checked_div checked_div_euclid checked_ilog \
    checked_ilog10 checked_ilog2 checked_mul checked_neg checked_pow checked_rem \
    checked_rem_euclid checked_shl checked_shr checked_sub count_ones count_zeros div_euclid \
    format_into highest_one ilog ilog10 ilog2 isolate_highest_one isolate_lowest_one isqrt \
    leading_ones leading_zeros lowest_one midpoint overflowing_add overflowing_div \
    overflowing_div_euclid overflowing_mul overflowing_neg overflowing_pow overflowing_rem \
    overflowing_rem_euclid overflowing_shl overflowing_shr overflowing_sub pow rem_euclid \
    reverse_bits rotate_left rotate_right saturating_add saturating_div saturating_mul \
    saturating_pow saturating_sub strict_add strict_div strict_div_euclid strict_mul strict_neg \
    strict_pow strict_rem strict_rem_euclid strict_shl strict_shr strict_sub swap_bytes to_be \
    to_be_bytes to_le to_le_bytes to_ne_bytes trailing_ones trailing_zeros unbounded_shl \
    unbounded_shr unchecked_add unchecked_mul unchecked_shl unchecked_shr unchecked_sub \
    wrapping_add wrapping_div wrapping_div_euclid wrapping_mul wrapping_neg wrapping_pow \
    wrapping_rem wrapping_rem_euclid wrapping_shl wrapping_shr wrapping_sub";

const SIGNED: &str = "abs cast_unsigned checked_abs checked_add_unsigned checked_isqrt \
    checked_sub_unsigned is_negative is_positive overflowing_abs overflowing_add_unsigned \
    overflowing_sub_unsigned saturating_abs saturating_add_unsigned saturating_neg \
    saturating_sub_unsigned signum strict_abs strict_add_unsigned strict_sub_unsigned \
    unchecked_neg unsigned_abs wrapping_abs wrapping_add_unsigned wrapping_sub_unsigned";

const UNSIGNED: &str = "bit_width borrowing_sub carrying_add carrying_mul carrying_mul_add \
    cast_signed checked_add_signed checked_next_multiple_of checked_next_power_of_two \
    checked_signed_diff checked_sub_signed div_ceil is_multiple_of is_power_of_two \
    next_multiple_of next_power_of_two overflowing_add_signed overflowing_sub_signed \
    saturating_add_signed saturating_sub_signed strict_add_signed strict_sub_signed \
    wrapping_add_signed wrapping_sub_signed";

const CHARACTERS: &str = "encode_utf16 encode_utf8 escape_debug escape_default escape_unicode \
    is_alphabetic is_alphanumeric is_control is_digit is_lowercase is_numeric is_uppercase \
    is_whitespace len_utf16 len_utf8 to_digit to_lowercase to_uppercase";

const TRUTH: &str = "ok_or ok_or_else then then_some";

/// Of a character and of a `u8`, which are only looked at.
const ASCII: &str = "eq_ignore_ascii_case is_ascii is_ascii_alphabetic is_ascii_alphanumeric \
    is_ascii_control is_ascii_digit is_ascii_graphic is_ascii_hexdigit is_ascii_lowercase \
    is_ascii_punctuation is_ascii_uppercase is_ascii_whitespace to_ascii_lowercase \
    to_ascii_uppercase";

/// The same, but these change it where it is.
const ASCII_CHANGES: &str = "make_ascii_lowercase make_ascii_uppercase";

/// How a function takes what it is called on, and how that is at hand.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Held {
    Value,
    Look,
    Change,
}

impl Held {
    pub(crate) fn of(ty: Ty) -> Held {
        match ty {
            Ty::Ref(_, false) => Held::Look,
            Ty::Ref(_, true) => Held::Change,
            _ => Held::Value,
        }
    }

    /// When Rust tries a function that takes this for something that is at hand as `given`:
    /// first as it stands, then the value, then a look at it, then a change of it.
    pub(crate) fn turn(self, given: Held) -> usize {
        match self {
            _ if self == given => 0,
            Held::Value => 1,
            Held::Look => 2,
            Held::Change => 3,
        }
    }
}

/// How the function of Rust called `name` takes a value of this type, if that has one by itself.
/// An `i64` stands for a `usize` as well, whose functions count where `is_any` says so.
pub(crate) fn by_itself(ty: Ty, name: &str, is_any: bool) -> Option<Held> {
    let has = |names: &str| names.split_ascii_whitespace().any(|n| n == name);
    let is_there = match ty {
        Ty::F64 | Ty::F32 if name == "total_cmp" => return Some(Held::Look),
        Ty::Char | Ty::Int(Whole::U8) if has(ASCII) => return Some(Held::Look),
        Ty::Char | Ty::Int(Whole::U8) if has(ASCII_CHANGES) => return Some(Held::Change),
        Ty::Bool if name == "toggle" => return Some(Held::Change),
        Ty::Int(Whole::U8) if name == "escape_ascii" => true,
        Ty::F64 | Ty::F32 => has(FLOATS),
        Ty::I64 => has(WHOLE) || has(SIGNED) || is_any && has(UNSIGNED),
        Ty::Int(Whole::I8 | Whole::I16 | Whole::I32) | I128 => has(WHOLE) || has(SIGNED),
        Ty::Int(_) | U128 => has(WHOLE) || has(UNSIGNED),
        Ty::Char => has(CHARACTERS),
        Ty::Bool => has(TRUTH),
        _ => false,
    };
    is_there.then_some(Held::Value)
}

/// Whether any of these types has a function of this name by itself.
pub(crate) fn is_of_numbers(name: &str) -> bool {
    let kinds = [Ty::F64, Ty::I64, Ty::Int(Whole::U8), Ty::Char, Ty::Bool];
    kinds.iter().any(|ty| by_itself(*ty, name, true).is_some())
}
