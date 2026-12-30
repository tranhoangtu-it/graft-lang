//! Numbers as they are written that have no room in the type that is declared for them.

use crate::ast::{wide_value, Kind, Node};
use crate::types::{is_tuple, Ty, Whole};

use super::context::Cx;
use super::Checker;

/// Whether a number of this kind can be `size`, or minus that.
fn has_room(kind: Whole, is_negative: bool, size: u128) -> bool {
    let bits = kind.bits();
    if matches!(kind, Whole::I8 | Whole::I16 | Whole::I32) {
        return size < (1 << (bits - 1)) + u128::from(is_negative);
    }
    size >> bits == 0 && !(is_negative && size > 0)
}

impl Checker<'_> {
    /// Reports every number in `n` that the declared type `ty` has no room for: `let x: u8 = 256;`.
    /// Only what somebody declared counts, not what a number was found to be by its use.
    pub(super) fn has_room_in(&mut self, n: &Node, ty: Ty, cx: &Cx<'_>) {
        match (n.kind, ty.target()) {
            (Kind::Int, Ty::Int(kind)) => self.fits(n, n, kind, false, cx),
            (Kind::Unary, Ty::Int(kind)) if n.val == "-" && n.kids[0].kind == Kind::Int => {
                self.fits(n, &n.kids[0], kind, true, cx);
            }
            (Kind::Ref, _) => self.has_room_in(&n.kids[0], ty, cx),
            (Kind::ArrayLit | Kind::ArrayRepeat, ty) => {
                let Some(elem) = ty.element() else {
                    return;
                };
                let values = if n.kind == Kind::ArrayRepeat {
                    1
                } else {
                    n.kids.len()
                };
                for value in &n.kids[..values] {
                    self.has_room_in(value, elem, cx);
                }
            }
            (Kind::StructLit, ty) if is_tuple(&n.val) => {
                for (part, ty) in n.kids.iter().zip(ty.tuple_parts().unwrap_or_default()) {
                    self.has_room_in(&part.kids[0], *ty, cx);
                }
            }
            (Kind::Call, Ty::Named("option" | "result", [inside, ..]))
                if n.kids.len() == 1 && matches!(n.val.as_str(), "some" | "ok") =>
            {
                self.has_room_in(&n.kids[0], *inside, cx);
            }
            (Kind::Block | Kind::Arm, _) => {
                if let Some(last) = n.kids.last() {
                    self.has_room_in(last, ty, cx);
                }
            }
            (Kind::If | Kind::Match, _) => {
                for way in &n.kids[1..] {
                    self.has_room_in(way, ty, cx);
                }
            }
            _ => {}
        }
    }

    fn fits(&mut self, n: &Node, digits: &Node, kind: Whole, is_negative: bool, cx: &Cx<'_>) {
        let size = wide_value(&digits.val).unwrap_or(u128::MAX);
        if has_room(kind, is_negative, size) {
            return;
        }
        let name = kind.name();
        let minus = if is_negative { "-" } else { "" };
        let msg = format!(
            "`{minus}{}` is out of range for `{name}`; declare a type that has room for it, or write `as {name}` behind it for what is left of it there",
            digits.val
        );
        let path = cx.path_of(n).unwrap_or_else(|| cx.path_str());
        self.emit("E0003", msg, n.span, path, None);
    }
}
