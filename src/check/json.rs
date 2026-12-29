//! What stands in `[]` after a JSON value. All else about JSON is a function of the library
//! with a type parameter.

use crate::ast::Node;
use crate::types::Ty;

use super::context::Cx;
use super::Checker;

impl<'s> Checker<'s> {
    /// What stands in `[]` after a JSON value: a key of an object or a place in a list.
    pub(super) fn json_index<'a>(&mut self, k: &'a Node, cx: &mut Cx<'a>) {
        let Some(got) = self.look(k, None, cx) else {
            return;
        };
        let ty = cx.resolve(got.ty).target();
        if ty != Ty::String && !ty.is_whole() {
            self.mismatch(cx, k, Ty::String, ty, "key");
        }
    }
}
