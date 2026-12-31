//! `map.entry(key).or_default()`: the place of an entry, which is there from then on. What
//! changes it says so by itself, `map[key].push(x)`; where it is only looked at, or lent to a
//! function, the entry is made first.
//!
//! And what a new value is where the type has an array in it. An array inside of something else
//! is a list for the rest of the compiler, and does not say any more how many elements it starts
//! with. So the types of the variables and the fields are kept as they were written.

use crate::ast::{Kind, Node};
use crate::lexer::T;
use crate::types::{is_tuple, Ty};

use super::changes::place_of;
use super::habits::{call, on_the_heap};
use super::stmts::compound;
use super::{Parser, R};

/// Functions that change what they are called on, whatever that is, so that `map[key]` before
/// one of them adds the entry. One that is missing here does no harm.
const CHANGES: [&str; 24] = [
    "push",
    "push_str",
    "push_back",
    "push_front",
    "insert",
    "extend",
    "extend_from_slice",
    "append",
    "entry",
    "remove",
    "pop",
    "pop_back",
    "pop_front",
    "clear",
    "retain",
    "truncate",
    "dedup",
    "sort",
    "sort_by",
    "sort_by_key",
    "sort_unstable",
    "get_mut",
    "iter_mut",
    "values_mut",
];

/// Functions that give the place of a value, and make the value where there is none.
const MAKES: [&str; 5] = [
    ".or_default",
    ".or_insert",
    ".or_insert_with",
    ".get_or_insert",
    ".get_or_insert_with",
];

const NO_LENGTH: &str = "an array is a list here, and nothing says how many elements a new one has in this map; declare the map with its type, `let mut m: HashMap<K, [i32; 3]> = ..`, or give them, as in `or_insert([0; 3])`";

const ONE_KEY: &str = "the elements are looked for by their positions in `map[key]`, and working out this key changes something; give it a name first: `let key = ..;`";

/// Whether working out a key once more gives another one, as far as the text says it.
fn changes_something(key: &Node) -> bool {
    let takes = matches!(&*key.val, ".next" | ".pop" | ".pop_front" | ".pop_back");
    key.kind == Kind::Ref && key.val == "&mut"
        || key.kind == Kind::Call && takes
        || key.kids.iter().any(changes_something)
}

/// `map.entry(key).or_default()` as a call that makes the entry, for the place `&mut map[key]`.
pub(crate) fn made_entry(place: Node) -> Node {
    made_with(place, call("empty", vec![]))
}

fn made_with(place: Node, value: Node) -> Node {
    let span = place.span;
    let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
    let mut all = place_of(place).kids;
    let body = new(Kind::Block, "", vec![value]);
    all.push(new(Kind::Lambda, "", vec![body]));
    new(Kind::Call, ".or_insert_with", all)
}

/// Added to the length of an array that a name says, `[u8; SIZE]`, or that stands behind a name
/// itself, `type Row = [u8; 9];`. It is a list everywhere, but how many elements a new one has
/// is known.
pub(super) const NAMED: u32 = 1 << 31;

/// The type with this added to the lengths of all its arrays, or with nothing added.
pub(super) fn with_lengths(ty: Ty, added: u32) -> Ty {
    ty.map(&mut |t| match t {
        Ty::Arr(elem, count) => {
            let elem = with_lengths(*elem, added).leak();
            Some(Ty::Arr(elem, count & !NAMED | added))
        }
        _ => None,
    })
}

/// The type with a `vec` for each of these arrays.
pub(super) fn without_named(ty: Ty) -> Ty {
    ty.map(&mut |t| match t {
        Ty::Arr(elem, count) if count & NAMED != 0 => Some(Ty::Vec(without_named(*elem).leak())),
        _ => None,
    })
}

/// The lengths of the arrays that a type is made of, the inner one first.
pub(super) fn lengths(ty: Ty) -> Vec<u32> {
    let mut all = Vec::new();
    let mut inner = ty;
    while let Ty::Arr(elem, count) = inner {
        all.insert(0, count & !NAMED);
        inner = *elem;
    }
    all
}

/// The type with a `vec` for each array that is inside of something else than an array.
pub(super) fn with_lists_inside(ty: Ty) -> Ty {
    match ty {
        Ty::Arr(elem, count) => Ty::Arr(with_lists_inside(*elem).leak(), count),
        Ty::Ref(inner, mutable) => Ty::Ref(with_lists_inside(*inner).leak(), mutable),
        Ty::Named(name, _) if is_tuple(name) => ty,
        other => on_the_heap(other),
    }
}

/// Whether there is an array inside of a map, as its values.
pub(super) fn keeps_arrays(ty: Ty) -> bool {
    fn is_array(ty: Ty) -> bool {
        let parts = ty.tuple_parts().unwrap_or_default();
        matches!(ty, Ty::Arr(..)) || parts.iter().any(|part| is_array(*part))
    }
    ty.any(&mut |t| matches!(t, Ty::Named("map" | "BTreeMap", [_, value]) if is_array(*value)))
}

/// What a value of a type begins with, if the type has a length that only the text says.
pub(super) fn start(ty: Ty) -> Option<Node> {
    if let Some(parts) = ty.tuple_parts() {
        let known: Vec<Option<Node>> = parts.iter().map(|part| start(*part)).collect();
        if known.iter().all(Option::is_none) {
            return None;
        }
        let each = known.into_iter();
        let values = each.map(|value| value.unwrap_or_else(|| call("empty", vec![])));
        return super::exprs::tuple(values.collect()).ok();
    }
    let Ty::Arr(elem, count) = ty else {
        return None;
    };
    let each = start(*elem).unwrap_or_else(|| call("empty", vec![]));
    let count = Node::new(Kind::Int, count.to_string(), vec![]);
    Some(Node::new(Kind::ArrayRepeat, "", vec![each, count]))
}

/// What a lock or a cell is around.
fn behind(ty: Ty) -> Ty {
    match ty.target() {
        Ty::Named("arc" | "refcell" | "cell" | "mutex" | "rwlock", [inner]) => behind(*inner),
        ty => ty,
    }
}

/// The type of what is found in a collection or an `option`.
fn inside(ty: Ty) -> Option<Ty> {
    match behind(ty) {
        Ty::Named("map" | "BTreeMap", [_, value]) => Some(*value),
        Ty::Named("option" | "deque", [value]) => Some(*value),
        Ty::Vec(e) | Ty::Arr(e, _) | Ty::Slice(e, _) => Some(*e),
        _ => None,
    }
}

/// The type of `[0; 3]` as far as it says how many elements there are.
fn of_literal(n: &Node) -> Ty {
    let count = match n.kind {
        Kind::ArrayRepeat if n.kids[1].kind == Kind::Int => n.kids[1].val.parse().ok(),
        Kind::ArrayLit if !n.kids.is_empty() => Some(n.kids.len() as u32),
        _ => None,
    };
    match count {
        Some(count) => Ty::Arr(of_literal(&n.kids[0]).leak(), count),
        None => Ty::Unit,
    }
}

impl Parser {
    /// Notes the type that was read last as the one of a variable or, with a dot before its name,
    /// of a field.
    pub(super) fn note_written(&mut self, name: &str) {
        let written = self.written.take();
        self.types_written.retain(|(known, _)| known != name);
        if let Some(ty) = written {
            self.types_written.push((name.to_string(), ty));
        }
    }

    /// Notes the type of the field that was read last under the name of its struct as well, if
    /// there is an array in it.
    pub(super) fn note_array_of(&mut self, owner: &str, field: &str) {
        let last = self.types_written.last().map(|(_, ty)| *ty);
        // Of these nothing is known but that they are not empty.
        if self.has_unknown_length {
            let unknown = (format!("{owner}.{field}"), Ty::Unit);
            return self.types_written.push(unknown);
        }
        // Another struct can have an array under this name.
        let is_doubted = self.array_fields.iter().any(|name| name == field);
        let is_told = |ty: &Ty| is_doubted || ty.any(&mut |t| matches!(t, Ty::Arr(..)));
        if let Some(ty) = last.filter(is_told) {
            self.types_written.push((format!("{owner}.{field}"), ty));
        }
    }

    /// The type of a field of a struct of the file with the arrays in it, if there are any, or
    /// `unit` for one with an array of a length that is not known. The struct may be declared
    /// further on.
    pub(super) fn type_of_field(&self, owner: &str, field: &str) -> Option<Ty> {
        let name = format!("{owner}.{field}");
        if let Some((_, ty)) = self.types_written.iter().find(|(known, _)| *known == name) {
            return Some(*ty);
        }
        let is = |t: &T, name: &str| matches!(t, T::Ident(w) if w == name);
        let mut pairs = self.toks.windows(2);
        let from = pairs.position(|w| w[0].t == T::Struct && is(&w[1].t, owner))?;
        let rest = &self.toks[from..];
        let open = from + rest.iter().position(|t| t.t == T::LBrace)?;
        let inside = &self.toks[open..super::traits::closing(&self.toks, open)];
        let at = inside
            .windows(2)
            .position(|w| is(&w[0].t, field) && w[1].t == T::Colon)?;
        let mut p = Parser::new(self.toks[open + at + 2..].to_vec(), self.file);
        p.aliases = self.aliases.clone();
        p.aliased_arrays = self.aliased_arrays.clone();
        p.counts = self.counts.clone();
        p.type_value().ok()?;
        match p.has_unknown_length {
            true => Some(Ty::Unit),
            false => p.written,
        }
    }

    /// Whether an array comes next that is written with its elements, none of which is a `vec`.
    pub(super) fn is_plain_array(&self) -> bool {
        let is_list = |t: &T| matches!(t, T::Ident(w) if w == "vec");
        // `[0; 3]` has a semicolon inside.
        let mut depth = 0;
        let value = self.toks[self.pos..].iter().take_while(|t| {
            match t.t {
                T::LBracket => depth += 1,
                T::RBracket => depth -= 1,
                _ => {}
            }
            depth > 0
        });
        *self.peek() == T::LBracket && !{ value }.any(|t| is_list(&t.t))
    }

    /// The same for a variable whose type nobody wrote, by its value.
    pub(super) fn note_value(&mut self, name: &str, value: &Node, is_array: bool) {
        self.written = match value.kind {
            Kind::ArrayLit | Kind::ArrayRepeat if is_array => Some(of_literal(value)),
            Kind::Ref | Kind::Var | Kind::Field => self.written_for(value),
            _ => None,
        };
        self.note_written(name);
    }
    /// The type of a place, or of what one of its functions finds there, as it was written.
    fn written_for(&self, n: &Node) -> Option<Ty> {
        let known = |name: &str| {
            let found = self.types_written.iter().find(|(known, _)| known == name);
            found.map(|(_, ty)| *ty)
        };
        match n.kind {
            Kind::Var | Kind::Field => match n.val.rsplit_once('.') {
                Some((_, field)) => known(&format!(".{field}")),
                None if n.kind == Kind::Field => known(&format!(".{}", n.val)),
                None => known(&n.val),
            },
            Kind::Index if n.kids[1].kind != Kind::Range => inside(self.written_for(&n.kids[0])?),
            Kind::Ref => self.written_for(&n.kids[0]),
            Kind::Call if !n.kids.is_empty() => {
                let of = self.written_for(&n.kids[0])?;
                match n.val.trim_start_matches('.') {
                    "lock" | "borrow" | "borrow_mut" | "read" | "write" | "clone" | "unwrap"
                    | "expect" => Some(of),
                    "get" | "get_mut" | "remove" | "pop" | "first" | "last" | "front" | "back"
                    | "pop_front" | "pop_back" | "or_insert_with" | "or_insert" => inside(of),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// `opt.unwrap_or_default()` and `std::mem::take(&mut place)` for a type with arrays in it,
    /// whose new value is written down.
    pub(super) fn start_written(&self, mut n: Node) -> Node {
        let is_one = |name: &str| n.kind == Kind::Call && n.val == name && n.kids.len() == 1;
        let (is_option, is_taken) = (is_one(".unwrap_or_default"), is_one("take"));
        if !is_option && !is_taken {
            return n;
        }
        let ty = self.written_for(&n.kids[0]).map(behind);
        let ty = match ty {
            Some(Ty::Named("option", [inner])) if is_option => Some(*inner),
            ty => ty,
        };
        if let Some(value) = ty.and_then(start) {
            n.val = if is_option { ".unwrap_or" } else { "replace" }.to_string();
            n.kids.push(value);
        }
        n
    }

    /// What becomes of the place `&mut map[key]` that `or_default()` or the like gave, which ends
    /// at `end`.
    pub(super) fn entry(&mut self, place: Node, is_default: bool, end: u32) -> R<Node> {
        let goes_on = matches!(self.peek(), T::Dot | T::LBracket);
        let is_changed = self.is_changed_next();
        if is_default && self.has_kept_arrays {
            let map = self.written_for(&place.kids[0].kids[0]);
            match map.and_then(inside) {
                Some(value) => {
                    if let Some(value) = start(value) {
                        return Ok(made_with(place, value));
                    }
                }
                // What is added to is no array, but one of its elements can be changed.
                None if is_changed && *self.peek() != T::LBracket => {}
                None => return self.err("E0005", NO_LENGTH.to_string()),
            }
        }
        if goes_on && !is_changed {
            return Ok(made_entry(place));
        }
        self.entry_until = end;
        Ok(place)
    }

    /// Whether the value that was read last is changed by what follows it.
    fn is_changed_next(&self) -> bool {
        self.is_changed_from(0)
    }

    /// The same for what follows so many tokens later.
    pub(super) fn is_changed_from(&self, after: usize) -> bool {
        let mut depth = 0;
        let rest = &self.toks[self.pos + after..];
        for (i, t) in rest.iter().enumerate() {
            match &t.t {
                T::LBracket => depth += 1,
                T::RBracket if depth > 0 => depth -= 1,
                _ if depth > 0 => {}
                T::Dot | T::Int(_) | T::Float(_) => {}
                T::Ident(path) if i > 0 && rest[i - 1].t == T::Dot => {
                    let is_call = rest.get(i + 1).is_some_and(|t| t.t == T::LParen);
                    if is_call {
                        let last = path.rsplit('.').next().unwrap_or(path);
                        return CHANGES.contains(&last);
                    }
                }
                t => return *t == T::Assign || compound(t).is_some(),
            }
        }
        false
    }

    /// Whether `*n`, whose `*` is the token at `at`, is the value that is there and not the place:
    /// for one that a function makes where there is none.
    pub(super) fn is_value_of_place(&self, n: &Node, at: usize) -> bool {
        n.kind == Kind::Call && MAKES.contains(&n.val.as_str()) && !self.is_place_here(at)
    }

    /// Whether `*n` is only another way to say `n`: `&mut *n` and `(*n).push(x)`.
    pub(super) fn is_handed_on(&self, at: usize) -> bool {
        let before = at.checked_sub(1).map(|i| &self.toks[i].t);
        let in_parentheses = before == Some(&T::LParen) && *self.peek() == T::RParen;
        before == Some(&T::Mut) || in_parentheses && matches!(self.peek2(), T::Dot | T::LBracket)
    }

    /// Whether what follows `*n` changes it: `*n += 1`, `(*n).push(x)`, `&mut *n`.
    pub(super) fn is_place_here(&self, at: usize) -> bool {
        let before = at.checked_sub(1).map(|i| &self.toks[i].t);
        let changes = |t: &T| *t == T::Assign || compound(t).is_some();
        let goes_on = |t: &T| changes(t) || matches!(t, T::Dot | T::LBracket);
        changes(self.peek())
            || matches!(before, Some(T::Amp | T::Mut))
            || before == Some(&T::LParen) && *self.peek() == T::RParen && goes_on(self.peek2())
    }

    /// `for x in map.entry(key).or_default().iter_mut().skip(1)`: such elements are found by their
    /// positions, so the entry is made by a statement of its own before the one that goes through
    /// it. `n` is the call of `iter_mut` in a chain that starts at `start`.
    pub(super) fn entry_before(&mut self, n: &Node, start: u32) -> R<()> {
        let at = self.toks.partition_point(|t| t.start < start);
        let before = at.checked_sub(1).map(|i| &self.toks[i].t);
        // Anywhere else it is not sure that this comes to pass.
        let begins = matches!(before, Some(T::Assign | T::Match | T::In));
        let goes_on = *self.peek() == T::Dot;
        if goes_on && n.kind == Kind::Call && n.kids[0].kind == Kind::Index {
            if changes_something(&n.kids[0].kids[1]) {
                return self.err("E0002", ONE_KEY.to_string());
            }
            if begins {
                self.before.push(made_entry(n.kids[0].clone()));
            }
        }
        Ok(())
    }

    /// The statement `s` with what has to be done before it, which comes first.
    pub(super) fn after_entries(&mut self, s: Node) -> Node {
        if self.before.is_empty() {
            return s;
        }
        let span = s.span;
        let made = std::mem::take(&mut self.before).into_iter();
        let mut all: Vec<Node> = made
            .map(|n| Node::new(Kind::ExprStmt, "", vec![n]).at(span))
            .collect();
        all.push(s);
        let first = all.remove(0);
        self.after.splice(0..0, all);
        first
    }
}
