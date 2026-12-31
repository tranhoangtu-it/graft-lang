//! `static` and `const`. A value that can be worked out when the program is compiled is a
//! constant either way. What has to call a function for it, as `Mutex::new(..)` does, gets its
//! value when it is first asked for, and keeps it.

use super::settle::settle;
use super::{habits, Parser, R};
use crate::ast::{is_static, Kind, Node, LAZY, STATIC};
use crate::lexer::T;
use crate::types::Ty;

const LAZY_TYPES: [&str; 3] = ["LazyLock", "sync::LazyLock", "std::sync::LazyLock"];

/// The type of a constant.
pub(super) fn kept_type(ty: Ty) -> Ty {
    habits::array_or_list(habits::kept(ty))
}

/// Whether a function has to run for a value.
fn needs_a_call(n: &Node) -> bool {
    // `atomic::new::<u64>` without its types
    let name = n.val.split("::<").next().unwrap_or(&n.val);
    let last = name.rsplit(['.', ':']).next().unwrap_or(name);
    let converts = crate::check::number_type(last).is_some();
    let is_known = matches!(last, "some" | "ok" | "err") || converts;
    let is_function = last.starts_with(|c: char| c.is_ascii_lowercase()) && !is_known;
    n.kind == Kind::Call && is_function || n.kids.iter().any(needs_a_call)
}

/// Makes a constant a `static`, whose value is worked out when it is first asked for.
pub(super) fn as_static(item: &mut Node) -> bool {
    let Some(value) = item.kids.pop() else {
        return false;
    };
    let span = value.span;
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
    // What a function gives is a list, however long it is.
    if let Some(ty @ Ty::Arr(..)) = item.kids[0].ty.get() {
        let list = habits::on_the_heap(ty);
        item.kids[0].val = list.name();
        item.kids[0].ty.set(list);
    }
    item.kind = Kind::Fn;
    item.kids.insert(0, new(Kind::Params, "", vec![]));
    item.kids.push(new(Kind::Effects, STATIC, vec![]));
    item.kids.push(new(Kind::Block, "", vec![value]));
    true
}

/// A constant that calls a function for its value is a `static`, and one that does not is a
/// constant, whatever it was before a patch. Whether that changed.
pub(super) fn settle_kind(item: &mut Node) -> bool {
    if item.kind == Kind::Const {
        // Nothing is no value to keep, so that is left to the checker.
        let is_nothing = item.kids[0].ty.get() == Some(Ty::Unit) || item.kids[0].val == "unit";
        return !is_nothing && needs_a_call(&item.kids[1]) && as_static(item);
    }
    // One for each type is a function in any case.
    let has_types = item.kids.len() > 4;
    if !is_static(item) || has_types || item.kids[2].val != STATIC || !item.kids[2].kids.is_empty()
    {
        return false;
    }
    let value = item.kids[3].kids.first().filter(|s| s.kind == Kind::Return);
    let value = value.and_then(|s| s.kids.first());
    if let Some(value) = value.filter(|v| !needs_a_call(v)).cloned() {
        item.kind = Kind::Const;
        item.kids.truncate(2);
        item.kids.remove(0);
        item.kids.push(value);
        return true;
    }
    false
}

impl Parser {
    /// `static NAME: type = value;`
    pub(super) fn static_item(&mut self) -> R<Node> {
        let (_, start, _) = self.bump()?;
        if *self.peek() == T::Mut {
            let msg = "two threads could change a `static mut` at once; write `static NAME: Mutex<T> = Mutex::new(..);`, or an atomic number, which change without `mut`";
            return self.err("E0002", msg.to_string());
        }
        // One of a type is `Name::X` in the canonical text, as with `const`.
        let (name, _, _) = self.function_name()?;
        let generics = self.generics()?.map_or(Vec::new(), |g| g.kids);
        self.expect(T::Colon)?;
        let is_lazy = matches!(self.peek(), T::Ident(w) if LAZY_TYPES.contains(&w.as_str()));
        if !is_lazy {
            let ty = self.type_node(kept_type)?;
            return self.constant(start, name, ty, generics);
        }
        self.bump()?;
        self.expect(T::Lt)?;
        let ty = self.type_node(kept_type)?;
        self.close_angle()?;
        let mut effects = self.effects()?;
        effects.val = LAZY.to_string();
        self.expect(T::Assign)?;
        let mut value = self.expr(0)?;
        let is_new = |n: &Node| {
            let of = n.val.strip_suffix("::new");
            of.is_some_and(|of| LAZY_TYPES.contains(&of)) && n.kids.len() == 1
        };
        if value.kind != Kind::Call || !is_new(&value) {
            let msg = "a `LazyLock` is written `LazyLock::new(|| value)`".to_string();
            return self.err("E0002", msg);
        }
        let made = value.kids.swap_remove(0);
        let body = match made.kind {
            Kind::Lambda if made.kids.len() == 1 => made.kids.into_iter().next(),
            Kind::Var => {
                let span = made.span;
                let call = Node::new(Kind::Call, made.val, vec![]).at(span);
                Some(Node::new(Kind::Block, "", vec![call]).at(span))
            }
            _ => None,
        };
        let Some(body) = body else {
            let msg = "`LazyLock::new` takes a function without parameters: `|| value`";
            return self.err("E0002", msg.to_string());
        };
        self.once(start, name, ty, effects, body)
    }

    /// The rest of `NAME: type = value;` from the effects or the `=` on.
    /// `generics` are its type parameters, see `own_constants.rs`.
    pub(super) fn constant(
        &mut self,
        start: u32,
        name: String,
        ty: Node,
        generics: Vec<Node>,
    ) -> R<Node> {
        let mut effects = self.effects()?;
        self.expect(T::Assign)?;
        let value = self.expr(0)?;
        if effects.kids.is_empty() {
            let (_, end) = self.expect(T::Semi)?;
            let mut item = Node::new(Kind::Const, name, vec![ty, value]).at(self.span(start, end));
            if !generics.is_empty() && as_static(&mut item) {
                let generics = Node::new(Kind::Generics, "", generics).at(item.span);
                item.kids.push(generics);
            }
            settle(&mut item);
            return Ok(item);
        }
        effects.val = STATIC.to_string();
        let span = value.span;
        let body = Node::new(Kind::Block, "", vec![value]).at(span);
        self.once(start, name, ty, effects, body)
    }

    fn once(&mut self, start: u32, name: String, ty: Node, effects: Node, body: Node) -> R<Node> {
        let (_, end) = self.expect(T::Semi)?;
        let params = Node::new(Kind::Params, "", vec![]).at(effects.span);
        let kids = vec![params, ty, effects, body];
        let mut item = Node::new(Kind::Fn, name, kids).at(self.span(start, end));
        settle(&mut item);
        Ok(item)
    }
}
