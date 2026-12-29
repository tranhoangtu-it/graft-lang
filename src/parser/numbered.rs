//! Enums whose variants have numbers of their own: `enum Level { Low = 1, High = 5 }`.

use crate::ast::{int_value, Kind, Node, Span};
use crate::types::{Ty, ORDERING};

use super::Parser;

/// The function that gives the number of a variant.
pub(crate) const NUMBER: &str = "discriminant";

/// The number a value stands for, if that can be seen.
fn number(n: &Node) -> Option<i64> {
    match n.kind {
        Kind::Int => int_value(&n.val),
        Kind::Unary if n.val == "-" => Some(number(&n.kids[0])?.wrapping_neg()),
        _ => None,
    }
}

impl Parser {
    /// Declares the function that gives the numbers of the variants of `name`, if any of them has
    /// one. One without a number has the next one after the variant before it. `is_ordered` is
    /// whether the values are compared, which goes by these numbers.
    pub(super) fn with_numbers(&mut self, name: &str, is_ordered: bool, span: Span) {
        let numbers = std::mem::take(&mut self.numbers);
        if numbers.iter().all(|(_, value)| value.is_none()) {
            return;
        }
        let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
        let int = |n: i64| match n < 0 {
            true => new(
                Kind::Unary,
                "-",
                vec![new(Kind::Int, &n.unsigned_abs().to_string(), vec![])],
            ),
            false => new(Kind::Int, &n.to_string(), vec![]),
        };
        let mut arms = vec![new(Kind::Var, "self", vec![])];
        let mut next = int(0);
        let mut known: Vec<Option<i64>> = Vec::new();
        for (variant, value) in numbers {
            let value = value.unwrap_or(next);
            known.push(number(&value));
            next = match number(&value) {
                Some(n) => int(n.wrapping_add(1)),
                None => new(Kind::Binary, "+", vec![value.clone(), int(1)]),
            };
            let pattern = new(Kind::Pattern, &format!("{name}::{variant}"), vec![]);
            let body = new(Kind::Block, "", vec![value]);
            arms.push(new(Kind::Arm, "", vec![pattern, body]));
        }
        let body = new(Kind::Match, "", arms);
        self.belongs_to(name, NUMBER, 1, Ty::I64, body, span);
        // They are compared by where they stand otherwise.
        let ascends = known.windows(2).all(|w| w[0].is_some() && w[0] < w[1]);
        if is_ordered && !ascends {
            let of = |who: &str| {
                let who = new(Kind::Var, who, vec![]);
                new(Kind::Call, &format!(".{NUMBER}"), vec![who])
            };
            let body = new(Kind::Call, ".cmp", vec![of("self"), of("other")]);
            self.belongs_to(name, "cmp", 2, ORDERING, body, span);
        }
    }

    /// Declares a function of the type `name` that looks at one or two of its values.
    fn belongs_to(
        &mut self,
        name: &str,
        function: &str,
        count: usize,
        ret: Ty,
        body: Node,
        span: Span,
    ) {
        let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
        let typed = |ty: Ty| {
            let node = new(Kind::Type, &ty.name(), vec![]);
            node.ty.set(ty);
            node
        };
        let own = Ty::Ref(Ty::named(name).leak(), false);
        let params = ["self", "other"][..count]
            .iter()
            .map(|p| new(Kind::Param, p, vec![typed(own)]));
        let parts = vec![
            new(Kind::Params, "", params.collect()),
            typed(ret),
            new(Kind::Effects, "", vec![]),
            new(Kind::Block, "", vec![body]),
        ];
        let mut f = new(Kind::Fn, &format!("{name}::{function}"), parts);
        super::settle(&mut f);
        self.hoisted.push(f);
    }
}
