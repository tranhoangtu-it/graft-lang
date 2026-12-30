//! Numbers among the type parameters: `const N: usize`. Such a parameter is one whose bound
//! says `const`, and `Ring<i64, 8>` has the number where a type stands otherwise. Lists carry no
//! length in their type here, so what an array says about `N` is asked of the array itself.

use crate::ast::{Kind, Node};
use crate::lexer::T;
use crate::types::{intern, Ty};

use super::{Parser, R};

/// The bound of a type parameter that stands for a number.
pub(crate) const CONST: &str = "const";

/// A `[T; N]` in the type of a parameter: the name, and the type of its elements.
pub(super) type Length = (String, Ty);

/// The number that a type argument is.
pub(crate) fn number_of(ty: Ty) -> Option<i64> {
    match ty {
        Ty::Named(digits, []) => digits.parse().ok(),
        _ => None,
    }
}

/// The type of the number that a type parameter with this bound stands for.
pub(crate) fn number_type(bound: Ty) -> Option<Ty> {
    match bound {
        Ty::Dyn(CONST, [ty]) => Some(*ty),
        _ => None,
    }
}

pub(super) fn is_number(param: &Node) -> bool {
    let bound = param.kids.first().and_then(|b| b.ty.get());
    bound.and_then(number_type).is_some()
}

/// The type parameters of a struct, and for those that are the length of an array the field that
/// has it and how far inside.
pub(super) struct Sized {
    params: Vec<Option<(String, usize)>>,
}

/// How long the list is that lies `depth` lists inside of a literal.
fn written_length(mut value: &Node, depth: usize) -> Option<String> {
    for _ in 0..depth {
        value = value.kids.first()?;
    }
    match value.kind {
        Kind::ArrayLit => Some(value.kids.len().to_string()),
        Kind::ArrayRepeat => {
            let count = value.kids.get(1)?;
            matches!(count.kind, Kind::Int | Kind::Var).then(|| count.val.clone())
        }
        _ => None,
    }
}

/// How far inside of a list of type `ty` the array lies: 0 for the list itself.
fn depth_of(ty: Ty, elem: Ty) -> Option<usize> {
    let mut at = ty.target();
    let mut depth = 0;
    loop {
        let (Ty::Vec(e) | Ty::Slice(e, _)) = at else {
            return None;
        };
        if *e == elem {
            return Some(depth);
        }
        at = *e;
        depth += 1;
    }
}

/// Whether an expression or a statement has a variable of this name in it.
pub(super) fn mentions(n: &Node, name: &str) -> bool {
    n.kind == Kind::Var && n.val == name || n.kids.iter().any(|k| mentions(k, name))
}

impl Parser {
    /// Keeps which fields of a struct say what its numbers are.
    pub(super) fn keep_lengths(
        &mut self,
        name: &str,
        generics: &Node,
        fields: &[Node],
        lengths: &[Vec<Length>],
    ) {
        let of = |param: &Node| {
            fields.iter().zip(lengths).find_map(|(f, all)| {
                let (_, elem) = all.iter().find(|(name, _)| *name == param.val)?;
                let depth = depth_of(f.kids.first()?.ty.get()?, *elem)?;
                Some((f.val.clone(), depth))
            })
        };
        let params: Vec<_> = generics.kids.iter().map(of).collect();
        if params.iter().any(Option::is_some) {
            self.sized.insert(name.to_string(), Sized { params });
        }
    }

    /// `Matrix<2, 3>` for `Matrix { cells: [[1, 2, 3], [4, 5, 6]] }`.
    pub(super) fn sized_type(&self, value: &Node) -> Option<Ty> {
        let sized = self.sized.get(&value.val)?;
        let args: Option<Vec<Ty>> = sized
            .params
            .iter()
            .map(|param| {
                let Some((field, depth)) = param else {
                    return Some(Ty::named("_"));
                };
                let given = value.kids.iter().find(|f| f.val == *field)?;
                let count = written_length(given.kids.first()?, *depth)?;
                Some(Ty::named(intern(&count)))
            })
            .collect();
        (value.kind == Kind::StructLit).then_some(())?;
        Some(Ty::with_args(&value.val, &args?))
    }

    /// `const N: usize` between the `<` and `>` after the name of an item.
    pub(super) fn number_param(&mut self) -> R<Node> {
        let start = self.expect(T::Const)?.0;
        let (name, ..) = self.ident("the name of a number")?;
        self.expect(T::Colon)?;
        let ty = self.type_value()?;
        if !ty.is_whole() {
            let msg = "a type parameter with `const` is a whole number; hand anything else over as a value".to_string();
            return self.err("E0002", msg);
        }
        let bound = Ty::Dyn(CONST, Ty::leak_all(&[ty]));
        let span = self.span(start, self.last_end);
        let node = Node::new(Kind::Type, format!("{CONST}<{}>", ty.name()), vec![]).at(span);
        node.ty.set(bound);
        Ok(Node::new(Kind::TypeParam, name, vec![node]).at(span))
    }

    /// `8`, `{8}` or `{N}` as a type argument.
    pub(super) fn number_arg(&mut self) -> R<Option<Ty>> {
        let is_braced = self.eat(&T::LBrace)?;
        let found = match self.peek() {
            T::Int(digits) => Some(Ty::Named(intern(digits), &[])),
            T::Ident(name) if is_braced => Some(Ty::named(name)),
            _ if is_braced => {
                let msg =
                    "a number that is worked out cannot stand here; give it a name with `const`"
                        .to_string();
                return self.err("E0002", msg);
            }
            _ => None,
        };
        if found.is_some() {
            self.bump()?;
        }
        if is_braced {
            self.expect(T::RBrace)?;
        }
        Ok(found)
    }

    /// Turns the numbers that only arrays of the parameters say into variables of the function:
    /// `let N = a.len();`. `lengths` has those of each parameter.
    pub(super) fn ask_lengths(
        generics: &mut Vec<Node>,
        own: usize,
        header: [&Node; 2],
        lengths: &[Vec<Length>],
    ) -> Vec<Node> {
        let [params, ret] = header;
        let mut asked = Vec::new();
        let mut at = 0;
        let count = own;
        generics.retain(|g| {
            at += 1;
            if at <= count || !is_number(g) {
                return true;
            }
            let named = |t: &Node| {
                let is_it = |t: Ty| matches!(t, Ty::Named(name, []) if name == g.val);
                t.ty.get().is_some_and(|ty| ty.any(&mut |t| is_it(t)))
            };
            // `Ring<T, N>` says it better.
            if params.kids.iter().any(|p| p.kids.iter().any(named)) || named(ret) {
                return true;
            }
            let found = params.kids.iter().zip(lengths).find_map(|(p, all)| {
                let ty = p.kids.first()?.ty.get()?;
                let (_, elem) = all.iter().find(|(name, _)| *name == g.val)?;
                Some((p, depth_of(ty, *elem)?))
            });
            let Some((p, depth)) = found else {
                return true;
            };
            let make = |kind, val: &str, kids| Node::new(kind, val, kids).at(p.span);
            let mut list = make(Kind::Var, &p.val, vec![]);
            for _ in 0..depth {
                list = make(Kind::Index, "", vec![list, make(Kind::Int, "0", vec![])]);
            }
            let len = make(Kind::Call, ".len", vec![list]);
            let unknown = make(Kind::Type, "_", vec![]);
            asked.push(make(Kind::Let, &g.val, vec![unknown, len]));
            false
        });
        asked
    }
}

/// `part.try_into().unwrap()` where an array of `count` elements is called for: the list, which
/// is one only if it has as many.
pub(super) fn as_array(mut n: Node, count: u32) -> Node {
    let is_call = |n: &Node, names: &[&str]| n.kind == Kind::Call && names.contains(&&*n.val);
    let is_made = is_call(&n, &[".unwrap", ".expect"])
        && is_call(&n.kids[0], &[".try_into"])
        && n.kids[0].kids.len() == 1;
    if !is_made {
        try_array(&mut n, count);
        return n;
    }
    let list = n.kids.swap_remove(0).kids.swap_remove(0);
    let count = Node::new(Kind::Int, count.to_string(), vec![]).at(n.span);
    Node::new(Kind::Call, ".to_array", vec![list, count]).at(n.span)
}

/// `list.try_into()?`, `list.try_into().ok()?` and the like, where nobody looks at the error: the
/// list, or the error that it has another length.
fn try_array(n: &mut Node, count: u32) {
    // `.map_err(|_| ..)`
    let ignores = |n: &Node| {
        let param = n.kids.get(1).and_then(|f| f.kids.first());
        param.is_some_and(|p| p.kind == Kind::Bind && p.val == "_")
    };
    let goes_on = match (n.kind, &*n.val) {
        (Kind::Try, _) => true,
        // An `unwrap_or_default` would give a list without elements.
        (Kind::Call, ".ok" | ".unwrap_or") => true,
        (Kind::Call, ".map_err" | ".unwrap_or_else") => ignores(n),
        (Kind::Call, ".ok_or" | ".ok_or_else" | ".unwrap" | ".expect") => {
            // Behind `.ok()` there is no error that could be shown.
            n.kids.first().is_some_and(|k| k.val != ".try_into")
        }
        _ => false,
    };
    let Some(before) = n.kids.first_mut().filter(|_| goes_on) else {
        return;
    };
    if before.kind == Kind::Call && before.val == ".try_into" && before.kids.len() == 1 {
        let count = Node::new(Kind::Int, count.to_string(), vec![]).at(before.span);
        before.val = ".try_array".to_string();
        before.kids.push(count);
        return;
    }
    try_array(before, count);
}
