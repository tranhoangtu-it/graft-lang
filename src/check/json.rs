//! `from_json::<T>(text)`, which says which type is read. All else about JSON is a
//! function of the library with a type parameter.

use crate::ast::Node;
use crate::types::Ty;

use super::context::Cx;
use super::types::Position;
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

    /// The name of the function and what its result has to be, for a name such as
    /// `from_json::<Person>`. `None` when what stands between `<>` is no type.
    pub(super) fn read_as<'n>(
        &mut self,
        n: &Node,
        written: &'n str,
        cx: &Cx<'_>,
    ) -> Option<(&'n str, Option<Ty>)> {
        let Some((name, rest)) = written.split_once("::<") else {
            return Some((written, None));
        };
        let Some(ty) = rest.strip_suffix('>').and_then(Ty::parse) else {
            return Some((written, None));
        };
        let ty = self.sigs.resolve_type(ty, cx.module, &cx.generics);
        let ty = self.check_given(n, ty, Position::Variable, cx)?;
        let result = Ty::with_args("result", &[ty, Ty::String]);
        Some((name, Some(result)))
    }
}
