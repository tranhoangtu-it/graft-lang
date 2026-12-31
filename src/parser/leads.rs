//! `impl Deref for Name`: a value that leads to another one, whose functions, fields and
//! elements are found as if they were its own. `fn deref` gives a place here, so that nothing is
//! copied, and where Rust goes on to it in silence, the canonical text says `name.deref()`; see
//! `check/leads.rs`.

use crate::ast::{Kind, Node};
use crate::lexer::{Token, T};
use crate::types::Ty;

use super::{handles, Parser};

/// Makes the value at the end of a function the place that it is a `&` to. False where it is
/// none: then a copy of it is given.
fn as_place(n: &mut Node) -> bool {
    match n.kind {
        Kind::Return | Kind::ExprStmt => n.kids.first_mut().is_some_and(as_place),
        Kind::Ref if n.val == "&" => {
            let inner = handles::unstarred(n.kids[0].clone());
            let is_one = matches!(inner.kind, Kind::Var | Kind::Field | Kind::Index);
            if is_one && !matches!(&inner.kids[..], [_, i] if i.kind == Kind::Range) {
                n.val = "&mut".to_string();
                n.kids[0] = inner;
                return true;
            }
            false
        }
        // `self.item.as_ref().unwrap()`
        Kind::Call if matches!(&*n.val, ".unwrap" | ".expect") => {
            let of = &mut n.kids[0];
            let is_place = |k: &Node| matches!(k.kind, Kind::Var | Kind::Field | Kind::Index);
            if of.kind == Kind::Call && matches!(&*of.val, ".seen" | ".as_ref") {
                let inner = of.kids[0].clone();
                if !is_place(&inner) {
                    return false;
                }
                of.val = ".as_mut".to_string();
                return true;
            }
            if !is_place(of) {
                return false;
            }
            let span = of.span;
            *of = Node::new(Kind::Call, ".as_mut", vec![of.clone()]).at(span);
            true
        }
        _ => false,
    }
}

impl Parser {
    /// Whether a value is a borrow in Rust by what the file says of the field or the function
    /// that gives it, which nothing here says any more.
    pub(super) fn is_lent_there(&self, n: &Node) -> bool {
        let name = match n.kind {
            Kind::Var | Kind::Field if n.kind == Kind::Field || n.val.contains('.') => {
                n.val.rsplit('.').next()
            }
            Kind::Call => n.val.rsplit(['.', ':']).next(),
            _ => None,
        };
        name.is_some_and(|name| self.lent_there.iter().any(|known| known == name))
    }

    /// The value without a star, where no star can say anything.
    pub(super) fn unstarred(&self, n: Node) -> Node {
        match self.beside.leads {
            true => n,
            false => handles::unstarred(n),
        }
    }

    /// `names.drain(..)` takes all out of what `names` leads to, and not `names` itself, as
    /// `take(&mut names)` would, which this is read as elsewhere.
    pub(super) fn all_of_lead(kids: &mut [Node]) {
        let [list, ends] = kids else {
            return;
        };
        if ends.kind != Kind::Range || !matches!(&*ends.val, ".." | "a..") {
            return;
        }
        let span = ends.span;
        let from = match ends.kids.first() {
            Some(from) => from.clone(),
            None => Node::new(Kind::Int, "0", vec![]).at(span),
        };
        let length = Node::new(Kind::Call, ".len", vec![list.clone()]).at(span);
        *ends = Node::new(Kind::Range, "a..b", vec![from, length]).at(span);
    }

    /// The functions of an `impl Deref for owner`.
    pub(super) fn leading(&mut self, owner: &str, items: Vec<Node>) -> Vec<Node> {
        let mut out = Vec::with_capacity(items.len() + 1);
        for mut f in items {
            let gives = f.kids[1].ty.get().filter(|_| f.val == "deref");
            let Some(target) = gives.map(Ty::target) else {
                out.push(f);
                continue;
            };
            let copies = self.copied_by_deref(owner, &f, target);
            let mut body = f.kids[3].clone();
            // A struct with one field is handed over as that, and lies nowhere: a copy it is.
            let is_slim = self
                .fields
                .get(owner)
                .is_some_and(|fields| fields.len() == 1);
            if !is_slim && body.kids.last_mut().is_some_and(as_place) {
                f.kids[3] = body;
                let place = Ty::Ref(target.leak(), true);
                let ty = Node::new(Kind::Type, place.name(), vec![]).at(f.kids[1].span);
                ty.ty.set(place);
                f.kids[1] = ty;
            }
            out.push(f);
            out.extend(copies);
        }
        out
    }

    /// `names.clone()` for a type that has no `Clone` is a copy of what it leads to.
    fn copied_by_deref(&self, owner: &str, deref: &Node, target: Ty) -> Option<Node> {
        if self
            .cloned
            .as_ref()
            .is_none_or(|all| all.iter().any(|n| n == owner))
        {
            return None;
        }
        let span = deref.span;
        let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
        let ret = new(Kind::Type, &target.name(), vec![]);
        ret.ty.set(target);
        let led = new(Kind::Call, ".deref", vec![new(Kind::Var, "self", vec![])]);
        let copy = new(Kind::Call, "clone", vec![new(Kind::Ref, "&", vec![led])]);
        let mut kids = vec![
            deref.kids[0].clone(),
            ret,
            deref.kids[2].clone(),
            new(Kind::Block, "", vec![copy]),
        ];
        kids.extend(deref.kids.get(4).cloned());
        Some(new(Kind::Fn, "clone", kids))
    }
}

/// The names of the fields that are a `&` and of the functions that return one. The values of a
/// `struct Name(..)` are called by their numbers.
pub(super) fn lent_there(toks: &[Token]) -> Vec<String> {
    let mut found = Vec::new();
    let mut function = None;
    for (i, w) in toks.windows(2).enumerate() {
        match (&w[0].t, &w[1].t) {
            (T::Struct, T::Ident(_)) => lent_fields(&toks[i..], &mut found),
            (T::Fn, T::Ident(name)) => {
                let own = name.rsplit("::").next().unwrap_or(name);
                // What `deref` gives is what a star stands for.
                function = Some(own).filter(|own| !own.starts_with("deref"));
            }
            (T::Arrow, T::Amp) => found.extend(function.take().map(str::to_string)),
            _ => {}
        }
    }
    found
}

/// Adds the fields that are a `&` of the struct whose declaration begins with these tokens.
fn lent_fields(declared: &[Token], found: &mut Vec<String>) {
    let mut depth = 0;
    let mut at = 0;
    let mut is_first = false;
    let mut name = None;
    for t in declared {
        match &t.t {
            T::Semi => return,
            T::LBrace | T::LParen => {
                depth += 1;
                is_first = depth == 1;
            }
            T::RBrace | T::RParen => {
                depth -= 1;
                if depth == 0 {
                    return;
                }
                // `pub(crate) name: ..`
                is_first = depth == 1 && name.is_none();
            }
            T::Comma if depth == 1 => {
                at += 1;
                is_first = true;
                name = None;
            }
            T::Ident(w) if depth == 1 && w == "pub" => {}
            T::Ident(w) if is_first => {
                name = Some(w.clone());
                is_first = false;
            }
            // Between a name and its type.
            T::Colon => is_first = depth == 1 && name.is_some(),
            T::Amp if is_first => {
                found.push(name.take().unwrap_or_else(|| at.to_string()));
                is_first = false;
            }
            _ => {}
        }
    }
}
/// The types that have a `Clone` by what the file says. `None` when it copies nothing.
pub(super) fn cloned(toks: &[Token]) -> Option<Vec<String>> {
    let asks = |t: &Token| matches!(&t.t, T::Ident(w) if w.ends_with("clone"));
    if !toks.iter().any(asks) {
        return None;
    }
    let is_clone = |t: &T| matches!(t, T::Ident(w) if crate::defs::last_part(w) == "Clone");
    let mut found = Vec::new();
    for (i, w) in toks.windows(2).enumerate() {
        let T::Ident(name) = &w[1].t else {
            continue;
        };
        let has_one = match w[0].t {
            // `#[derive(Clone)]` before it
            T::Struct | T::Enum => {
                let before = toks[..i].iter().rev();
                let mut before =
                    before.take_while(|t| !matches!(t.t, T::RBrace | T::Semi | T::LBrace));
                before.any(|t| is_clone(&t.t))
            }
            T::For => i > 0 && is_clone(&toks[i - 1].t),
            _ => false,
        };
        if has_one {
            found.push(name.clone());
        }
    }
    Some(found)
}
