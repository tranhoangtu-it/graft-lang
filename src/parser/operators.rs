//! `impl Mul<f64> for Vector` and the like. A type can have several functions for one operator,
//! which are told apart by what stands on the right side; here each has a name of its own.

use crate::ast::{is_value, Kind, Node};
use crate::lexer::{Token, T};
use crate::types::Ty;

use super::conversions::{meaning, words_of};
use super::habits::{kept, looked_at};
use super::{Parser, R};

/// The traits of operators with the operator each is for.
const OPERATORS: [(&str, &str); 22] = [
    ("Add", "+"),
    ("Sub", "-"),
    ("Mul", "*"),
    ("Div", "/"),
    ("Rem", "%"),
    ("BitAnd", "&"),
    ("BitOr", "|"),
    ("BitXor", "^"),
    ("Shl", "<<"),
    ("Shr", ">>"),
    ("AddAssign", "+"),
    ("SubAssign", "-"),
    ("MulAssign", "*"),
    ("DivAssign", "/"),
    ("RemAssign", "%"),
    ("BitAndAssign", "&"),
    ("BitOrAssign", "|"),
    ("BitXorAssign", "^"),
    ("Neg", "-"),
    ("Not", "!"),
    ("Index", "[]"),
    ("IndexMut", "[]"),
];

/// The operator a trait of Rust is for.
pub(super) fn operator(name: &str) -> Option<&'static str> {
    OPERATORS.iter().find(|(own, _)| *own == name).map(|o| o.1)
}

/// Whether a word is a type that a literal can be of: `f64`, and also the `T` of
/// `impl<T> MulAssign<T>` and any other type than those with a name of their own.
fn is_for_numbers(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_lowercase()) || word.len() == 1
}

/// Whether the function `add_assign` or the like that begins with these tokens, or a name for a
/// type in the file, takes a number on the right side.
pub(super) fn is_number_assigned(function: &[Token], names: &[String]) -> bool {
    let head = function.iter().take_while(|t| t.t != T::RParen);
    let of = head.filter_map(|t| match &t.t {
        T::Ident(word) => Some(word),
        _ => None,
    });
    of.last()
        .is_some_and(|word| is_for_numbers(word) || names.iter().any(|n| n == word))
}

/// The same for the text of another file.
pub(super) fn says_number_assigned(text: &str) -> bool {
    text.split("_assign(").skip(1).any(|rest| {
        let params = rest.split(')').next().unwrap_or_default();
        let of = params.rsplit(':').next().unwrap_or_default();
        is_for_numbers(of.trim_start_matches([' ', '&']))
    })
}

/// The same for a function that was read already.
pub(super) fn takes_number_assigned(function: &Node) -> bool {
    let params = &function.kids[0].kids;
    let of = params.get(1).and_then(|p| p.kids[0].ty.get());
    function.val.contains("_assign") && !matches!(of.map(Ty::target), None | Some(Ty::Named(..)))
}

/// Whether all a function does is to use the operator it is for: `&self + &other`. In Rust that
/// is another function, for borrows, which is the same one here.
fn hands_on(f: &Node, operator: &str) -> bool {
    let params: Vec<&str> = f.kids[0].kids.iter().map(|p| p.val.as_str()).collect();
    let body: Vec<&Node> = f.kids[3].kids.iter().collect();
    let [value] = body.as_slice() else {
        return false;
    };
    let value = match value.kind {
        Kind::Return => value.kids.first(),
        _ => Some(*value).filter(|v| is_value(v)),
    };
    value.is_some_and(|v| {
        v.val == operator
            && matches!(v.kind, Kind::Binary | Kind::Unary)
            && v.kids.len() == params.len()
            && v.kids.iter().zip(&params).all(|(k, p)| {
                let k = looked_at(k.clone());
                k.kind == Kind::Var && k.val == **p
            })
    })
}

impl Parser {
    /// The functions of an `impl` of the trait `of_trait` for `owner`. `operand` is the type on
    /// the right side, if it is not the same.
    pub(super) fn of_operator(
        &mut self,
        owner: &str,
        of: Ty,
        (of_trait, operand): (&str, Option<Ty>),
        items: Vec<Node>,
    ) -> R<Vec<Node>> {
        let Some(sign) = operator(of_trait) else {
            return Ok(items);
        };
        let operand = kept(operand.unwrap_or(of)).target();
        let mut out = Vec::with_capacity(items.len());
        for mut f in items {
            if f.kind != Kind::Fn || hands_on(&f, sign) {
                continue;
            }
            let full = format!("{owner}::{}", f.val);
            let known = self.operands.entry(full).or_default();
            if let Some((_, first)) = known.iter().find(|(ty, _)| *ty == operand) {
                let same = meaning(first)
                    .zip(meaning(&f))
                    .is_some_and(|(a, b)| a.same_tree(&b));
                if same {
                    continue;
                }
                let msg = format!("two ways to work out `{sign}` for a `{owner}` and a `{}`: a borrow and the value itself are one here, so one `impl` is enough for both", operand.name());
                return self.err("E0103", msg);
            }
            known.push((operand, f.clone()));
            if known.len() > 1 {
                f.val = format!("{}_{}", f.val, words_of(operand));
            }
            out.push(f);
        }
        Ok(out)
    }
}
