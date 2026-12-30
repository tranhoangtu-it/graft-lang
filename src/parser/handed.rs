//! Iterators that a function is handed: `fn sum(mut it: impl Iterator<Item = i32>)`, where
//! `it.next()` takes the next value, and `fn word(cs: &mut impl Iterator<Item = char>)`, after
//! which the caller goes on where the function stopped. A list does not go on, a deque does.

use crate::ast::{Kind, Node};
use crate::types::Ty;

use super::habits::call;
use super::Parser;

impl Parser {
    /// The type of the parameter `name`, whose type was just read as `ty`: one that is an
    /// iterator to be taken from is a deque. `is_own` says that it can change here.
    pub(super) fn handed(&mut self, name: &str, ty: Option<Ty>, is_own: bool) -> Option<Ty> {
        let is_iterator = std::mem::take(&mut self.of_iterator);
        match ty? {
            Ty::Ref(&Ty::Vec(elem), true) if is_iterator => {
                self.taken_from.push((name.to_string(), false));
                let deque = Ty::Named("deque", std::slice::from_ref(elem));
                Some(Ty::Ref(deque.leak(), true))
            }
            // `Chars`, `Peekable<I>` and the like
            Ty::Ref(&Ty::Named("deque", _), true) => {
                self.taken_from.push((name.to_string(), false));
                None
            }
            Ty::Vec(_) if is_iterator && is_own => {
                self.taken_from.push((name.to_string(), true));
                None
            }
            _ => None,
        }
    }

    /// The variables that such parameters are in the body that comes next, as far as something
    /// takes values from them.
    pub(super) fn own_iterators(&mut self, params: &mut Node) -> Vec<Node> {
        let mut own = Vec::new();
        for (name, is_list) in std::mem::take(&mut self.taken_from) {
            if !self.is_iterated(&name) && !self.is_asked_in_part(&name) {
                continue;
            }
            let end = self.end_of_function();
            self.one_by_one.push((name.clone(), end));
            self.handed_out.push((name.clone(), end));
            let param = params.kids.iter_mut().find(|p| p.val == name);
            let Some(param) = param.filter(|_| is_list) else {
                continue;
            };
            param.kind = Kind::Param;
            let span = param.span;
            let ty = Node::new(Kind::Type, "_", vec![]).at(span);
            let list = Node::new(Kind::Var, name.as_str(), vec![]).at(span);
            let deque = call(".to_deque", vec![list]).at(span);
            own.push(Node::new(Kind::LetMut, name, vec![ty, deque]).at(span));
        }
        own
    }
}
