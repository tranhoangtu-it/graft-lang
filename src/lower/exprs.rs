//! Expressions: places, literals, operators, and what puts values together.

use super::flow::can_leave;
use super::types::{fit, ROUNDED};
use super::values::Place;
use super::{internal, Lowerer, R};
use crate::ast::{int_value, Kind, Node};
use crate::check::{self, evaluate, Value, FRESH};
use crate::defs::{module_of, Signatures};
use crate::instance::Instance;
use crate::ir::{Bin, Callee, Cell, Expr, Stmt, Un};
use crate::layout::{makeup, Part};
use crate::link::STATIC_SLOT;
use crate::parser::{number_of, CONST};
use crate::types::{Ty, BIG, ERROR, JSON_VALUE, LEN, U64};

/// A list of at least this many constants is copied from read-only data.
const MIN_COPIED: usize = 4;

/// Words of a constant that every function which uses it may hold for itself.
const MAX_REPEATED: usize = 64;

/// The place an expression names, or where the value it makes was put.
#[derive(Clone, Debug)]
pub(super) struct Spot {
    pub(super) place: Place,
    pub(super) ty: Ty,
    /// The variable that owns the value and the word in it where the value starts.
    /// None for what is borrowed, and for what lies in a heap cell.
    pub(super) owner: Option<(usize, usize)>,
    /// It is part of something with a function `drop`, which has to see it later. Who wants it
    /// gets a copy.
    pub(super) held: bool,
}

impl Spot {
    /// The part of it that lies at `place`.
    pub(super) fn part(&self, place: Place, part: &Part, types: &Signatures) -> Spot {
        let owner = self.owner.filter(|_| !part.in_cell);
        Spot {
            place,
            ty: part.ty,
            owner: owner.map(|(var, first)| (var, first + part.at)),
            held: self.held || types.destructor(self.ty).is_some(),
        }
    }
}

fn is_text(ty: Ty) -> bool {
    ty == Ty::String
}

/// Whether the expression names a place instead of making a value.
pub(crate) fn is_place(n: &Node) -> bool {
    matches!(n.kind, Kind::Var | Kind::Field | Kind::Index) && !check::is_own_element(n)
}

impl<'a> Lowerer<'a> {
    // ---- places -----------------------------------------------------------

    /// Where the value of an expression is. What is made on the spot and owns
    /// something is kept until the statement ends.
    pub(super) fn spot(&mut self, n: &'a Node) -> R<Spot> {
        let spot = self.spot_itself(n)?;
        match n.ty.behind() {
            Some((_, value)) => {
                let value = self.concrete(value);
                Ok(self.through(spot, value))
            }
            None => Ok(spot),
        }
    }

    /// The same, for a handle not yet what the expression stands for.
    fn spot_itself(&mut self, n: &'a Node) -> R<Spot> {
        match n.kind {
            Kind::Ref => return self.spot(&n.kids[0]),
            Kind::Unary if n.val == "*" => return self.spot(&n.kids[0]),
            Kind::Call if matches!(self.target(n), Some((check::LOOKED_AT, _))) => {
                return self.spot(&n.kids[0]);
            }
            Kind::Var => {
                if let Some(spot) = self.variable(&n.val)? {
                    return Ok(spot);
                }
                if let Some(spot) = self.constant_spot(n)? {
                    return Ok(spot);
                }
            }
            Kind::Field => {
                let base = self.spot(&n.kids[0])?;
                return self.fields(base, &n.val);
            }
            Kind::Index if !check::is_own_element(n) => return self.element(n),
            _ => {}
        }
        let (ty, _) = self.made(n)?;
        let values = self.value_itself(n)?;
        if let Ty::Ref(inner, _) = ty {
            // It gives a place: the word is the address.
            let word = values.into_iter().next().unwrap_or(Expr::Const(0));
            let at = self.steady(word);
            return Ok(Spot {
                place: self.place_of(at, ty)?,
                ty: *inner,
                owner: None,
                held: false,
            });
        }
        let values = self.sized(values, n, ty)?;
        self.kept(values, ty)
    }

    /// A value made on the spot as a place.
    pub(super) fn kept(&mut self, values: Vec<Expr>, ty: Ty) -> R<Spot> {
        if !self.layouts.is_owned(ty) {
            return Ok(Spot {
                place: Place::Words(values),
                ty,
                owner: None,
                held: false,
            });
        }
        let var = self.vars.len();
        Ok(Spot {
            place: self.keep(values, ty)?,
            ty,
            owner: Some((var, 0)),
            held: false,
        })
    }

    /// The variable or the part of one that `path` names. None when it is no
    /// variable.
    pub(super) fn variable(&mut self, path: &str) -> R<Option<Spot>> {
        let (root, fields) = path.split_once('.').unwrap_or((path, ""));
        let spot = match self.find(root) {
            Some(var) => {
                if let Some((at, of)) = self.vars[var].cursor {
                    // The one it stands for now, whatever it does later.
                    let ty = self.vars[var].ty;
                    let mut now = Expr::Get(at);
                    self.hold(&mut now);
                    let spot = Spot {
                        place: self.place_of(now, of)?,
                        ty,
                        owner: None,
                        held: false,
                    };
                    return match fields.is_empty() {
                        true => Ok(Some(spot)),
                        false => self.fields(spot, fields).map(Some),
                    };
                }
                let v = &self.vars[var];
                Spot {
                    place: v.place.clone(),
                    ty: v.ty,
                    owner: (!v.owners.is_empty()).then_some((var, 0)),
                    held: false,
                }
            }
            None => match self.variable_around(root)? {
                Some(spot) => spot,
                None => return Ok(None),
            },
        };
        if fields.is_empty() {
            return Ok(Some(spot));
        }
        self.fields(spot, fields).map(Some)
    }

    fn fields(&mut self, mut spot: Spot, path: &str) -> R<Spot> {
        if let Place::Words(words) = &mut spot.place {
            // Only some of the words are read from here on.
            if words.len() > 1 {
                self.hold_all(words);
            }
        }
        for name in path.split('.') {
            spot = self.through_all(spot);
            if let (Ty::Named("range", [kind]), "start" | "end") = (spot.ty, name) {
                // The first word is where the numbers start, and the fourth is the end.
                let at = if name == "start" { 0 } else { 3 };
                spot = Spot {
                    place: spot.place.part(at, 1),
                    ty: *kind,
                    owner: None,
                    held: false,
                };
                continue;
            }
            if let Some((_, at)) = self.types.numbered(spot.ty, name) {
                let part = self.layouts.shape(spot.ty)?.members[0][at];
                spot = spot.part(self.part(&spot.place, &part), &part, self.types);
                continue;
            }
            let at = match spot.ty {
                Ty::Named(t, _) => self.types.type_def(t).and_then(|d| d.position(name)),
                _ => None,
            };
            let Some(at) = at else {
                return internal(format!("no field `{name}` in `{}`", spot.ty.name()));
            };
            let part = self.layouts.shape(spot.ty)?.members[at][0];
            spot = spot.part(self.part(&spot.place, &part), &part, self.types);
        }
        Ok(spot)
    }

    /// The words of `a..b` as a value: where it starts, the step, how many there are, the end as
    /// it is written and whether that is one of them.
    fn range(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        let ty = self.ty(n)?;
        if let Some(ty) = ty.element() {
            if ty == Ty::Char {
                let mut from = [self.word(&n.kids[0])?];
                let to = self.after(&mut from, |s| s.word(&n.kids[1]))?;
                let [from] = from;
                let through = Expr::Const(i64::from(n.val.contains('=')));
                return Ok(vec![self.runtime("__char_range", vec![from, to, through])]);
            }
            return Ok(vec![self.wide_range(n, ty)?]);
        }
        let mut from = [self.word(&n.kids[0])?];
        if n.kids.len() == 1 {
            let [from] = from.map(|from| self.steady(from));
            let end = Expr::Const(i64::MAX);
            let count = Expr::bin(Bin::Sub, end.clone(), from.clone());
            return Ok(vec![from, Expr::Const(1), count, end, Expr::Const(0)]);
        }
        let to = self.after(&mut from, |s| s.word(&n.kids[1]))?;
        let [from] = from.map(|from| self.steady(from));
        let to = self.steady(to);
        let through = n.val.contains('=');
        let kind = ty.items().unwrap_or(Ty::I64);
        let mut count = match kind {
            Ty::Char => {
                let mut words = vec![from.clone(), to.clone(), Expr::Const(i64::from(through))];
                words.extend(self.blame(n));
                self.runtime("__char_count", words)
            }
            _ => self.how_many(kind, &from, &to, through),
        };
        self.hold(&mut count);
        let through = Expr::Const(i64::from(through));
        Ok(vec![from, Expr::Const(1), count, to, through])
    }

    /// How many numbers there are from one to another, or as many as can be counted.
    fn how_many(&mut self, kind: Ty, from: &Expr, to: &Expr, through: bool) -> Expr {
        let has_sign = kind != U64;
        if let (Expr::Const(a), Expr::Const(b)) = (from, to) {
            let of = |n: i64| {
                if has_sign {
                    i128::from(n)
                } else {
                    i128::from(n as u64)
                }
            };
            let count = of(*b) - of(*a) + i128::from(through);
            return Expr::Const(count.clamp(0, i128::from(i64::MAX)) as i64);
        }
        let is_there = match (has_sign, through) {
            (true, false) => Bin::Lt,
            (true, true) => Bin::Le,
            (false, false) => Bin::Ult,
            (false, true) => Bin::Ule,
        };
        let some = Expr::bin(is_there, from.clone(), to.clone());
        let mut all = Expr::bin(Bin::Sub, to.clone(), from.clone());
        // From 0 on they are no more than can be counted, and of a smaller kind never.
        let is_far = match (kind, from) {
            (Ty::I64, Expr::Const(from)) => *from < 0,
            (kind, _) => matches!(kind, Ty::I64 | U64),
        };
        if is_far {
            self.hold(&mut all);
            let too_many = Expr::bin(Bin::Shr, all.clone(), Expr::Const(63));
            let all_or_none = Expr::bin(Bin::Or, all, too_many);
            all = Expr::bin(Bin::And, all_or_none, Expr::Const(i64::MAX));
        }
        if through {
            self.hold(&mut all);
            let more = Expr::bin(Bin::Ne, all.clone(), Expr::Const(i64::MAX));
            all = Expr::bin(Bin::Add, all, more);
        }
        Expr::bin(Bin::Mul, all, some)
    }

    /// `base[from..to]`: what is in there, the list or the string, and the ends.
    pub(super) fn ends_of(&mut self, n: &'a Node) -> R<(Spot, Vec<Expr>)> {
        let base = self.spot(&n.kids[0])?;
        let range = &n.kids[1];
        let mut words = [base.place.word(0)];
        self.hold_all(&mut words);
        let [list] = words;
        let mut ends = range.kids.iter();
        let mut bounds = vec![Expr::Const(0)];
        if !range.val.starts_with('.') {
            if let Some(from) = ends.next() {
                bounds = vec![self.word(from)?];
            }
        }
        let to = match ends.next() {
            Some(to) => {
                let to = self.after(&mut bounds, |s| s.word(to))?;
                match range.val.contains('=') {
                    true => super::add(to, 1),
                    false => to,
                }
            }
            None => list.clone().len(),
        };
        bounds.push(to);
        let mut words = vec![list];
        words.extend(bounds);
        Ok((base, words))
    }

    /// Lends `base[from..to]` to be changed where it is. Gives the word that is the list then,
    /// and what was in front of the elements.
    pub(super) fn part_of_list(&mut self, n: &'a Node) -> R<(Expr, Expr)> {
        let (base, mut words) = self.ends_of(n)?;
        let Some(elem) = base.ty.element() else {
            return internal(format!("`{}` has no elements", base.ty.name()));
        };
        let step = 8 * self.layouts.stride(elem)? as i64;
        self.hold_all(&mut words);
        let [list, from, to] = [0, 1, 2].map(|i| words[i].clone());
        words.extend(self.blame(n));
        let check = self.runtime("__check_part", words);
        self.out.push(Stmt::Do(check));
        let before = Expr::bin(Bin::Mul, from.clone(), Expr::Const(step));
        let at = self.steady(Expr::bin(Bin::Add, list, before));
        let kept = self.steady(Place::at(at.clone()).word(0));
        let count = Expr::bin(Bin::Sub, to, from);
        let begin = self.runtime("__put_length", vec![at.clone(), count]);
        self.out.push(Stmt::Do(begin));
        Ok((at, kept))
    }

    /// `base[from..to]`, a copy of part of a list or a string.
    fn slice(&mut self, n: &'a Node) -> R<Spot> {
        let (base, mut words) = self.ends_of(n)?;
        words.extend(self.blame(n));
        let ty = self.ty(n)?;
        let part = match base.ty.element() {
            Some(e) => self.library("std::vec::slice", Ty::leak_all(&[e]), words),
            None => self.runtime("std::string::slice", words),
        };
        self.kept(vec![part], ty)
    }

    /// The element of a map under a key; a missing one is added with a value to start from.
    fn fresh_entry(&mut self, n: &'a Node, base: Spot, ty: Ty) -> R<Spot> {
        if self.has_own_start(ty)? {
            let at = self.started_slot(n, base, ty)?;
            return Ok(Spot {
                place: Place::at(at),
                ty,
                owner: None,
                held: false,
            });
        }
        let at = self.map_slot(n, base)?;
        let at = self.steady(at);
        let place = Place::at(at);
        // A new one is all zeros. What owns something is never zero otherwise, but in an
        // `option` it is.
        let owners = match ty {
            Ty::Named("option", _) => Vec::new(),
            _ => self.layouts.owners(ty)?,
        };
        for word in owners {
            let word = place.part(word, 1);
            let empty = self.aside(|s| s.write(word.clone(), vec![Expr::Text(String::new())]))?;
            let is_new = Expr::bin(Bin::Eq, word.word(0), Expr::Const(0));
            self.out.push(Stmt::If(is_new, empty, Vec::new()));
        }
        Ok(Spot {
            place,
            ty,
            owner: None,
            held: false,
        })
    }

    /// `base[index]`
    fn element(&mut self, n: &'a Node) -> R<Spot> {
        if check::is_lent_part(n) {
            let (at, kept) = self.part_of_list(n)?;
            self.declare_part(&at, kept);
            return Ok(Spot {
                place: Place::Words(vec![at]),
                ty: self.ty(n)?,
                owner: None,
                held: false,
            });
        }
        if n.kids[1].kind == Kind::Range {
            return self.slice(n);
        }
        let base = self.spot(&n.kids[0])?;
        let line = self.line(n);
        if let Ty::Named(kind @ ("map" | "BTreeMap"), [key, value]) = base.ty {
            let is_fresh = matches!(self.target(n), Some((FRESH, _)));
            if is_fresh && self.types.has_start(*value) {
                return self.fresh_entry(n, base, *value);
            }
            let mut words = vec![self.borrowed(base.place, base.ty)?];
            let at = self.after(&mut words, |s| s.lend(&n.kids[1], *key))?;
            words.push(at);
            words.extend(self.blame(n));
            let function = match kind {
                "map" => "__map_at",
                _ => "__btree_at",
            };
            let found = self.library(function, Ty::leak_all(&[*key, *value]), words);
            return Ok(Spot {
                place: Place::at(found),
                ty: *value,
                owner: None,
                held: false,
            });
        }
        if let Ty::Named(JSON_VALUE, _) = base.ty {
            return self.json_place(n, base);
        }
        if let Ty::Named("deque", [ty]) = base.ty {
            // Its two lists, and which of them holds the element.
            let place = self.steady_place(base.place);
            let mut words = vec![place.word(0), place.word(1)];
            let at = self.after(&mut words, |s| s.word(&n.kids[1]))?;
            words.push(at);
            words.push(Expr::Const(8 * self.layouts.stride(*ty)? as i64));
            words.extend(self.blame(n));
            let found = self.runtime("__deque_place", words);
            return Ok(Spot {
                place: Place::at(found),
                ty: *ty,
                owner: None,
                held: false,
            });
        }
        let mut list = [base.place.word(0)];
        let index = Box::new(self.after(&mut list, |s| s.word(&n.kids[1]))?);
        let [list] = list;
        let base_word = Box::new(list);
        if is_text(base.ty) {
            return Ok(Spot {
                place: Place::Words(vec![Expr::Byte {
                    base: base_word,
                    index,
                    line,
                }]),
                ty: Ty::I64,
                owner: None,
                held: false,
            });
        }
        let Some(ty) = base.ty.element() else {
            return internal(format!("`{}` has no elements", base.ty.name()));
        };
        let place = Place::at(Expr::Elem {
            base: base_word,
            index,
            stride: self.layouts.stride(ty)? as u32,
            line,
        });
        Ok(Spot {
            place: self.lent_there(ty, place)?,
            ty: match ty {
                Ty::Ref(inner, _) => *inner,
                ty => ty,
            },
            owner: None,
            held: false,
        })
    }

    /// Takes the value out of a place: a copy, or the value itself.
    pub(super) fn take(&mut self, spot: Spot) -> R<Vec<Expr>> {
        let Spot {
            place,
            ty,
            owner,
            held,
        } = spot;
        // A list that is only lent has no owner here, so whoever takes it over gets a copy.
        if self.copies && matches!(ty, Ty::Slice(..) | Ty::Arr(..)) {
            return self.clone_of(ty, place);
        }
        if !self.layouts.is_owned(ty) {
            return self.read(place, ty);
        }
        if held || self.copies {
            return self.clone_of(ty, place);
        }
        let width = self.layouts.width(ty)?;
        if let Some((var, at)) = owner {
            let values = self.read(place, ty)?;
            self.moved(var, at, width);
            return Ok(values);
        }
        if let Place::Words(words) = &place {
            // A variable that stands for a literal owns nothing.
            if matches!(words[..], [Expr::Text(_)]) {
                return Ok(words.clone());
            }
        }
        // In a heap cell: what is left there owns nothing any more.
        let place = self.steady_place(place);
        let mut values = place.words(width);
        self.hold_all(&mut values);
        for word in self.layouts.owners(ty)? {
            self.write(place.part(word, 1), vec![Expr::Const(0)])?;
        }
        Ok(values)
    }

    /// The word that stands for a value that is only looked at, see `borrowed`.
    pub(super) fn lend(&mut self, n: &'a Node, ty: Ty) -> R<Expr> {
        let ty = ty.target();
        if ty == ERROR && self.is_other_error(n)? {
            let made = self.error_of(n)?;
            let place = self.kept(made, ERROR)?.place;
            return self.borrowed(place, ERROR);
        }
        if ty == Ty::String && n.kind != Kind::Ref && self.seen(n)? == Ty::Char {
            return self.added(n);
        }
        if ty == Ty::String && n.kind == Kind::Ref && self.seen(&n.kids[0])? == Ty::Char {
            return self.added(&n.kids[0]);
        }
        let spot = self.spot(n)?;
        if matches!(ty, Ty::Dyn(..)) && spot.ty != ty {
            return self.object_lent(spot.place, spot.ty, ty)?.address();
        }
        if spot.ty != ty && spot.ty.leads_as(ty).is_some() {
            // `Rc::downgrade(&log)` for a `Weak<dyn Listener>`: one more owner until it is done.
            let own = self.clone_of(spot.ty, spot.place)?;
            let made = self.known_by_trait(own, spot.ty, ty)?;
            let place = self.kept(made, ty)?.place;
            return self.borrowed(place, ty);
        }
        self.borrowed(spot.place, ty)
    }

    /// Like `lend`, for one that is still needed when `later` have been evaluated. The
    /// checker saw to it that they leave alone what owns something; what is copied is
    /// copied now, unless they can do nothing to it.
    pub(super) fn lend_apart(&mut self, n: &'a Node, ty: Ty, later: &'a [Node]) -> R<Expr> {
        let spot = self.spot(n)?;
        let is_copied = !matches!(ty, Ty::Arr(..) | Ty::Slice(..)) && !self.layouts.is_owned(ty);
        if is_copied && self.layouts.width(ty)? > 1 && later.iter().any(acts) {
            let values = self.read(spot.place, ty)?;
            return self.boxed(values)?.address();
        }
        self.borrowed(spot.place, ty)
    }

    // ---- values -----------------------------------------------------------

    /// The words of a value that is one word.
    pub(super) fn word(&mut self, n: &'a Node) -> R<Expr> {
        let mut values = match self.gives_place(n) {
            true => self.spot(n)?.place.words(1),
            false => self.value(n)?,
        };
        match values.pop() {
            Some(v) if values.is_empty() => Ok(v),
            _ if self.flow.stopped => Ok(Expr::Const(0)),
            _ => internal(format!("`{}` is not one word", n.kind.name())),
        }
    }

    /// The words of a value of type `ty`, whatever they are when evaluating it
    /// never ends.
    pub(super) fn value_of(&mut self, n: &'a Node, ty: Ty) -> R<Vec<Expr>> {
        if super::stmts::is_of_parts(n) {
            return self.part_by_way(n);
        }
        if let Ty::Ref(..) = ty {
            let place = self.spot(n)?.place;
            return Ok(vec![match self.flow.stopped {
                true => Expr::Const(0),
                false => self.word_of(place, ty)?,
            }]);
        }
        if self.gives_place(n) {
            let spot = self.spot(n)?;
            return self.take(spot);
        }
        if let Ty::Dyn(..) = ty {
            let own = self.ty(n)?;
            if own != ty {
                let values = self.value_of(n, own)?;
                return match self.flow.stopped {
                    true => Ok(vec![Expr::Const(0); self.layouts.width(ty)?]),
                    false => self.object(values, own, ty),
                };
            }
        }
        if ty.behind().is_some() || matches!(ty, Ty::Named("weak", _)) {
            let own = self.ty(n)?;
            if own != ty && own.leads_as(ty).is_some() {
                let values = self.value_of(n, own)?;
                return self.known_by_trait(values, own, ty);
            }
        }
        let values = match ty == ERROR && self.is_other_error(n)? {
            true => self.error_of(n)?,
            false => self.value(n)?,
        };
        self.sized(values, n, ty)
    }

    fn sized(&mut self, mut values: Vec<Expr>, n: &Node, ty: Ty) -> R<Vec<Expr>> {
        let width = self.layouts.width(ty)?;
        if self.flow.stopped {
            values.resize(width, Expr::Const(0));
        }
        if values.len() != width {
            return internal(format!(
                "a {} `{}` of {} words as `{}`",
                n.kind.name(),
                n.val,
                values.len(),
                ty.name()
            ));
        }
        Ok(values)
    }

    /// The word that is a place as a value of the type `ty`, a borrow: the address, or what
    /// is there when that is one word which is only looked at.
    pub(super) fn word_of(&mut self, place: Place, ty: Ty) -> R<Expr> {
        match ty {
            // An array stays where it is, so its word will do.
            Ty::Ref(inner, false) | Ty::Ref(inner @ Ty::Arr(..), _) => self.borrowed(place, *inner),
            _ => place.address(),
        }
    }

    /// The place that such a word is.
    pub(super) fn place_of(&self, word: Expr, ty: Ty) -> R<Place> {
        match ty {
            Ty::Ref(inner, false) | Ty::Ref(inner @ Ty::Arr(..), _) => self.lent(word, *inner),
            _ => Ok(Place::at(word)),
        }
    }

    /// Whether the node is a call or the like that gives a place and not a value.
    pub(super) fn gives_place(&self, n: &Node) -> bool {
        !is_place(n)
            && n.kind != Kind::Ref
            && matches!(n.ty.get().map(|t| self.concrete(t)), Some(Ty::Ref(..)))
    }

    /// Whether a value that goes where an `error` is called for has to be made one.
    fn is_other_error(&self, n: &Node) -> R<bool> {
        Ok(!matches!(self.ty(looked_into(n))?, ERROR | Ty::Unit))
    }

    /// What is no `error` as one, where one is called for. The value itself stays.
    fn error_of(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        let ty = self.ty(looked_into(n))?;
        let word = self.lend(n, ty)?;
        let symbol = self.symbol_of(check::ANY_ERROR, Ty::leak_all(&[ty]));
        self.result_of(Callee::Fn(symbol), vec![word], ERROR)
    }

    fn value(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        if n.ty.behind().is_some() {
            let spot = self.spot(n)?;
            return self.take(spot);
        }
        let values = self.value_itself(n)?;
        if n.kind == Kind::Var && n.ty.get().and_then(Ty::called_once).is_some() {
            // The name of a function, or a variable that holds a plain one.
            let is_once = match self.find(&n.val) {
                Some(var) => self.vars[var].ty.called_once().is_some(),
                None => self.target(n).is_none(),
            };
            if let (false, [function]) = (is_once, values.as_slice()) {
                return Ok(vec![self.plain_once(function.clone())?]);
            }
        }
        Ok(values)
    }

    /// The same, for a handle not yet what the expression stands for.
    fn value_itself(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        let one = |e| Ok(vec![e]);
        match n.kind {
            Kind::Int if self.ty(n)?.is_wide() => Ok(Self::wide_literal(n)),
            Kind::Int if self.ty(n)? == BIG => match int_value(&n.val) {
                Some(v) => one(self.runtime("__big_of", vec![Expr::Const(v)])),
                None => {
                    let mut words = vec![Expr::Text(n.val.clone())];
                    words.extend(self.blame(n));
                    one(self.runtime("__big_in", words))
                }
            },
            Kind::Int => {
                let v = int_value(&n.val).unwrap_or(0);
                one(Expr::Const(match self.ty(n)? {
                    Ty::F64 => (v as f64).to_bits() as i64,
                    Ty::F32 => f64::from(v as f32).to_bits() as i64,
                    _ => v,
                }))
            }
            Kind::Float => {
                let v = match self.ty(n)? {
                    Ty::F32 => f64::from(n.val.parse::<f32>().unwrap_or(0.0)),
                    _ => n.val.parse().unwrap_or(0.0),
                };
                one(Expr::Const(v.to_bits() as i64))
            }
            Kind::Char if self.ty(n)? == Ty::String => one(Expr::Text(n.val.clone())),
            Kind::Char => one(Expr::Const(check::literal(n).unwrap_or(0))),
            Kind::Bool => one(Expr::Const(i64::from(n.val == "true"))),
            Kind::Str => one(Expr::Text(n.val.clone())),
            Kind::Var => match self.variable(&n.val)? {
                Some(spot) => self.take(spot),
                None => match self.constant_spot(n)? {
                    Some(spot) => match &spot.place {
                        Place::Words(w) if matches!(w[..], [Expr::Text(_)]) => Ok(w.clone()),
                        _ => self.clone_of(spot.ty, spot.place),
                    },
                    None => self.name(n),
                },
            },
            Kind::Index if check::is_own_element(n) => self.own_operator(n),
            Kind::Field | Kind::Index => {
                let spot = self.spot(n)?;
                self.take(spot)
            }
            Kind::Unary if n.val == "*" => {
                let spot = self.spot(n)?;
                match self.target(n) {
                    Some((check::COPIED, _)) => self.clone_of(spot.ty, spot.place),
                    _ => self.take(spot),
                }
            }
            Kind::Unary | Kind::Binary if self.target(n).is_some() => self.own_operator(n),
            Kind::Unary | Kind::Binary if !self.generics.is_empty() => match self.calculated(n)? {
                Some(values) => Ok(values),
                None => self.plain_operator(n),
            },
            Kind::AssignIndex => self.own_operator(n),

            Kind::Unary | Kind::Binary => self.plain_operator(n),
            Kind::Call => {
                let mark = self.vars.len();
                let mut values = self.call(n)?;
                if self.vars[mark..].iter().any(|v| v.is_part) {
                    // The rest of the statement can use the lists again.
                    self.after(&mut values, |s| s.end_parts(mark, |_| true))?;
                }
                Ok(values)
            }
            Kind::ArrayLit => one(self.list(n)?),
            Kind::ArrayRepeat => one(self.repeated(n)?),
            Kind::StructLit => self.struct_literal(n),
            Kind::Try => self.propagate(n),
            Kind::As => {
                let to = self.ty(n)?;
                self.value_of(&n.kids[0], to)
            }
            Kind::If | Kind::Match | Kind::Loop => self.chosen(n),
            Kind::Lambda => one(self.lambda(n)?),
            Kind::Range => self.range(n),
            // `best = &x;` for something that is copied.
            Kind::Ref => self.value(&n.kids[0]),
            _ => internal(format!("a {} is no value", n.kind.name())),
        }
    }

    /// An operator between values of the types of the library.
    fn plain_operator(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        if self.is_wide_operator(n)? {
            return self.wide_operator(n);
        }
        Ok(vec![match n.kind {
            Kind::Unary => self.unary(n)?,
            _ => self.binary(n)?,
        }])
    }

    /// Evaluates what nobody takes.
    pub(super) fn discard(&mut self, values: Vec<Expr>) {
        for v in values {
            if !matches!(
                v,
                Expr::Const(_) | Expr::Get(_) | Expr::Addr(..) | Expr::Text(_)
            ) {
                self.out.push(Stmt::Do(v));
            }
        }
    }

    /// The constant `n` names, or a field of one.
    fn constant_spot(&mut self, n: &Node) -> R<Option<Spot>> {
        let Some((full, args)) = self.target(n) else {
            return Ok(None);
        };
        // `T::NAME` is the one of the type that the parameter stands for.
        let of_param = args
            .first()
            .filter(|ty| self.types.const_for(full, **ty).is_some());
        let own = of_param.and_then(|ty| {
            let name = crate::defs::last_part(full);
            let made = self.types.function_for(*ty, name, &[]);
            made.or_else(|| Some((crate::types::intern(&self.types.const_for(full, *ty)?), &[])))
        });
        let (full, args) = own.unwrap_or((full, args));
        let whole = match self.sigs.constant(full) {
            Some(def) => Spot {
                place: Place::Words(self.constant(full)?),
                ty: def.ty,
                owner: None,
                held: false,
            },
            None => match self.sigs.function(full).filter(|f| f.is_static) {
                Some(f) => {
                    let ty = self.types.filled(f.ret, &f.generics, args);
                    self.static_spot(full, args, ty)?
                }
                None => return Ok(None),
            },
        };
        let spot = match n.val.split_once('.') {
            Some((_, fields)) => self.fields(whole, fields)?,
            None => whole,
        };
        Ok(Some(spot))
    }

    /// Where a `static` is, which is worked out here if nobody has asked for it before.
    fn static_spot(&mut self, full: &'static str, args: &'static [Ty], ty: Ty) -> R<Spot> {
        // Later code with another type of the same name has another place.
        let type_ = match self.is_hot {
            true => makeup(vec![ty], self.types),
            false => String::new(),
        };
        let make = self.symbol_of(full, args);
        let name = if args.is_empty() { full } else { &make };
        let slot = Expr::Table(format!("{STATIC_SLOT}{name} {type_}"));
        let make = Expr::FnValue(make);
        let at = self.library("__static", Ty::leak_all(&[ty]), vec![slot, make]);
        Ok(Spot {
            place: Place::Memory {
                base: self.steady(at),
                offset: 0,
            },
            ty,
            owner: None,
            held: false,
        })
    }

    /// A name that is no variable or constant: a variant without values or a
    /// function.
    fn name(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        if n.val == crate::ast::NOTHING {
            return Ok(Vec::new());
        }
        let Some((full, args)) = self.target(n) else {
            return internal(format!("`{}` was not looked up", n.val));
        };
        if full == CONST {
            return match args.first().copied().and_then(number_of) {
                Some(number) => Ok(vec![Expr::Const(number)]),
                None => internal(format!("`{}` is no number", n.val)),
            };
        }
        if self.types.variant(full).is_some() {
            return self.variant(n, full, args);
        }
        let symbol = self.symbol_of(full, args);
        Ok(vec![Expr::FnValue(symbol)])
    }

    // ---- constants --------------------------------------------------------

    pub(super) fn constant(&mut self, full: &'static str) -> R<Vec<Expr>> {
        let cells = self.constant_cells(full)?;
        Ok(cells
            .into_iter()
            .enumerate()
            .map(|(i, c)| match c {
                Cell::Word(v) => Expr::Const(v),
                Cell::Text(t) => Expr::Text(t),
                c if c.size() > MAX_REPEATED => Expr::Table(self.need(Instance::Table(full, i))),
                c => Expr::Data(Box::new(c)),
            })
            .collect())
    }

    /// The words of a constant, not yet anywhere.
    pub(super) fn constant_cells(&self, full: &str) -> R<Vec<Cell>> {
        let Some(def) = self.sigs.constant(full) else {
            return internal(format!("no constant `{full}`"));
        };
        let value = evaluate(self.sigs, module_of(full), &def.value, def.ty)
            .map_err(|(_, why)| format!("internal error: constant `{full}`: {why}"))?;
        let mut cells = Vec::new();
        self.cells(&value, def.ty, &mut cells)?;
        Ok(cells)
    }

    /// Appends the words of a constant.
    fn cells(&self, value: &Value, ty: Ty, to: &mut Vec<Cell>) -> R<()> {
        match (value, ty) {
            (Value::Int(v), _) => to.push(Cell::Word(*v)),
            (Value::Wide(v), _) => {
                to.extend([(*v >> 64) as i64, *v as i64].map(Cell::Word));
            }
            (Value::Float(v), _) => to.push(Cell::Word(v.to_bits() as i64)),
            (Value::Bool(v), _) => to.push(Cell::Word(i64::from(*v))),
            (Value::Text(t), _) => to.push(Cell::Text(t.clone())),
            (Value::Group(all), Ty::Named(..)) => {
                let shape = self.layouts.shape(ty)?;
                let parts: Vec<Part> = shape.members.iter().map(|m| m[0]).collect();
                self.part_cells(all, &parts, to)?;
                to.extend(shape.alive.map(|_| Cell::Word(1)));
            }
            (Value::Variant(at, all), _) => {
                let shape = self.layouts.shape(ty)?;
                let end = to.len() + shape.width;
                to.push(Cell::Word(*at as i64));
                self.part_cells(all, &shape.members[*at], to)?;
                to.resize(end, Cell::Word(0));
                if shape.alive.is_some() {
                    to[end - 1] = Cell::Word(1);
                }
            }
            (Value::Group(all), _) => {
                let Some(elem) = ty.element() else {
                    return internal(format!("a constant list as `{}`", ty.name()));
                };
                let stride = self.layouts.stride(elem)?;
                let mut inside = Vec::with_capacity(all.len() * stride);
                for (i, v) in all.iter().enumerate() {
                    self.cells(v, elem, &mut inside)?;
                    inside.resize((i + 1) * stride, Cell::Word(0));
                }
                to.push(Cell::List(all.len() as i64, inside));
            }
        }
        Ok(())
    }

    fn part_cells(&self, values: &[Value], parts: &[Part], to: &mut Vec<Cell>) -> R<()> {
        for (v, part) in values.iter().zip(parts) {
            if part.in_cell {
                let mut inside = Vec::new();
                self.cells(v, part.ty, &mut inside)?;
                to.push(Cell::Words(inside));
            } else {
                self.cells(v, part.ty, to)?;
            }
        }
        Ok(())
    }

    // ---- operators --------------------------------------------------------

    fn unary(&mut self, n: &'a Node) -> R<Expr> {
        let ty = self.seen(&n.kids[0])?;
        if ty == BIG {
            let value = self.lend(&n.kids[0], ty)?;
            return Ok(self.runtime("__big_neg", vec![value]));
        }
        let value = self.word(&n.kids[0])?;
        Ok(match (n.val.as_str(), ty) {
            ("-", Ty::F64 | Ty::F32) => match value {
                Expr::Const(v) => Expr::Const((-f64::from_bits(v as u64)).to_bits() as i64),
                v => Expr::Un(Un::FNeg, Box::new(v)),
            },
            ("-", _) => match value {
                Expr::Const(v) => Expr::Const(v.wrapping_neg()),
                v => Expr::Un(Un::Neg, Box::new(v)),
            },
            (_, Ty::Bool) => value.negated(),
            _ => fit(ty, Expr::Un(Un::BitNot, Box::new(value))),
        })
    }

    fn binary(&mut self, n: &'a Node) -> R<Expr> {
        let op = n.val.as_str();
        let [left, right] = n.kids.as_slice() else {
            return internal("an operator without two sides");
        };
        if matches!(op, "&&" | "||") {
            return self.logic(n);
        }
        let mut ty = self.seen(left)?;
        if is_text(ty) && op == "+" {
            return self.join(left, right);
        }
        // A length beside a number of a kind is of that kind, as the checker has it.
        if matches!(ty, Ty::I64 | LEN) && !matches!(op, "<<" | ">>") {
            ty = ty.with_whole(
                Some(self.seen(right)?)
                    .filter(|t| t.is_whole())
                    .unwrap_or(ty),
            );
        }
        if ty == BIG || self.seen(right)? == BIG {
            let mut a = [self.lend_big(left)?];
            let b = self.after(&mut a, |s| s.lend_big(right))?;
            let [a] = a;
            return self.big_operation(op, a, b, n);
        }
        let mut a = [self.lend_apart(left, ty, std::slice::from_ref(right))?];
        // An array beside a `vec` reads the same.
        let b = self.after(&mut a, |s| s.lend(right, ty))?;
        let [a] = a;
        let line = self.line(n);
        self.operation(op, ty, a, b, line)
    }

    /// An operand of an operation on whole numbers of any size: one of them, or an `i64`.
    pub(super) fn lend_big(&mut self, n: &'a Node) -> R<Expr> {
        if self.seen(n)? == BIG {
            return self.lend(n, BIG);
        }
        let word = self.word(n)?;
        let made = match self.seen(n)? {
            U64 => self.runtime("std::u64::big", vec![word]),
            _ => self.runtime("__big_of", vec![word]),
        };
        let made = self.kept(vec![made], BIG)?;
        Ok(made.place.word(0))
    }

    pub(super) fn big_operation(&mut self, op: &str, a: Expr, b: Expr, n: &Node) -> R<Expr> {
        let function = match op {
            "+" => "__big_add",
            "-" => "__big_sub",
            "*" => "__big_mul",
            "/" => "__big_div",
            "%" => "__big_rem",
            _ => return self.operation(op, BIG, a, b, 0),
        };
        let mut words = vec![a, b];
        if matches!(op, "/" | "%") {
            words.extend(self.blame(n));
        }
        Ok(self.runtime(function, words))
    }

    /// `a op b` for two words that stand for values of type `ty`.
    pub(super) fn operation(&mut self, op: &str, ty: Ty, a: Expr, b: Expr, line: u32) -> R<Expr> {
        let float = ty.has_point();
        let bin = match op {
            "==" | "!=" => {
                let same = self.equal(ty, a, b)?;
                return Ok(match (op, same) {
                    ("==", same) => same,
                    (_, Expr::Bin(Bin::Eq, a, b)) => Expr::Bin(Bin::Ne, a, b),
                    (_, Expr::Bin(Bin::FEq, a, b)) => Expr::Bin(Bin::FNe, a, b),
                    (_, same) => same.negated(),
                });
            }
            "<" | "<=" | ">" | ">=" if ty == U64 => match op {
                "<" => Bin::Ult,
                "<=" => Bin::Ule,
                ">" => Bin::Ugt,
                _ => Bin::Uge,
            },
            "<" | "<=" | ">" | ">=" => {
                let (whole, point) = match op {
                    "<" => (Bin::Lt, Bin::FLt),
                    "<=" => (Bin::Le, Bin::FLe),
                    ">" => (Bin::Gt, Bin::FGt),
                    _ => (Bin::Ge, Bin::FGe),
                };
                return Ok(match ty {
                    Ty::F64 | Ty::F32 => Expr::bin(point, a, b),
                    Ty::I64 | Ty::Int(_) | Ty::Bool | Ty::Char => Expr::bin(whole, a, b),
                    _ => {
                        let order = self.order(ty, a, b)?;
                        self.ordered(whole, ty, order)
                    }
                });
            }
            "%" if float => return Ok(self.runtime("__rest_of", vec![a, b])),
            "/" | "%" if !float => {
                return Ok(Expr::Div {
                    remainder: op == "%",
                    signed: ty != U64,
                    lhs: Box::new(a),
                    rhs: Box::new(b),
                    line,
                })
            }
            "+" if float => Bin::FAdd,
            "-" if float => Bin::FSub,
            "*" if float => Bin::FMul,
            "/" => Bin::FDiv,
            "+" => Bin::Add,
            "-" => Bin::Sub,
            "*" => Bin::Mul,
            "&" => Bin::And,
            "|" => Bin::Or,
            "^" => Bin::Xor,
            // What goes beyond the bits of the number is lost.
            "<<" => return Ok(fit(ty, Expr::bin(Bin::Shl, a, b))),
            ">>" if ty == U64 => Bin::Ushr,
            ">>" => Bin::Shr,
            _ => return internal(format!("no operator `{op}`")),
        };
        let found = Expr::bin(bin, a, b);
        Ok(match ty {
            Ty::F32 => self.rounded(found),
            _ => found,
        })
    }

    /// The `f32` that is closest to an `f64`.
    pub(super) fn rounded(&mut self, number: Expr) -> Expr {
        match number {
            Expr::Const(v) => {
                let short = f64::from_bits(v as u64) as f32;
                Expr::Const(f64::from(short).to_bits() as i64)
            }
            number => self.runtime(ROUNDED, vec![number]),
        }
    }

    /// `left + right` for strings. A string made on the spot takes the other in.
    fn join(&mut self, left: &'a Node, right: &'a Node) -> R<Expr> {
        let is_literal = matches!(left.kind, Kind::Str | Kind::Char);
        let grows = self.ty(left)? == Ty::String && !is_place(left) && !is_literal;
        let mut words = Vec::new();
        let mut guards = Vec::new();
        if grows {
            words = self.value_of(left, Ty::String)?;
            if can_leave(right) {
                self.guard(&mut words, Ty::String, &mut guards)?;
            }
        } else {
            words.push(self.lend(left, Ty::String)?);
        }
        let more = self.after(&mut words, |s| s.added(right))?;
        words.push(more);
        self.release(&guards)?;
        Ok(self.runtime(if grows { "__add" } else { "__join" }, words))
    }

    /// What is added to a text: another one, or a character as a text of its own.
    pub(super) fn added(&mut self, n: &'a Node) -> R<Expr> {
        if self.seen(n)? != Ty::Char {
            return self.lend(n, Ty::String);
        }
        let code = self.word(n)?;
        let text = self.runtime("__show_char", vec![Expr::Text(String::new()), code]);
        Ok(self.kept(vec![text], Ty::String)?.place.word(0))
    }

    // ---- values made of values --------------------------------------------

    /// Makes sure that values which are still pending are freed when evaluating
    /// the next ones leaves the function.
    pub(super) fn guard(&mut self, values: &mut [Expr], ty: Ty, guards: &mut Vec<usize>) -> R<()> {
        if !self.layouts.is_owned(ty) {
            return Ok(());
        }
        for v in values.iter_mut() {
            self.hold(v);
        }
        guards.push(self.vars.len());
        self.keep(values.to_vec(), ty)?;
        self.is_half();
        Ok(())
    }

    /// The last variable holds what is there of a value while the rest is worked out.
    fn is_half(&mut self) {
        if let Some(v) = self.vars.last_mut() {
            v.is_half = true;
        }
    }

    /// Whoever the guarded values were for has them now.
    pub(super) fn release(&mut self, guards: &[usize]) -> R<()> {
        for var in guards {
            let width = self.layouts.width(self.vars[*var].ty)?;
            self.moved(*var, 0, width);
        }
        Ok(())
    }

    fn struct_literal(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        let Some((name, args)) = self.target(n) else {
            return internal(format!("no struct `{}`", n.val));
        };
        if let Some((def, owner, at)) = self.types.variant(name) {
            let names = def.names_inside(at);
            let shape = self.layouts.shape(Ty::with_args(owner, args))?;
            let mut words = shape.nothing();
            words[0] = Expr::Const(at as i64);
            let place = |init: &&'a Node| names.iter().position(|f| *f == init.val);
            let fields: Vec<(Part, &'a Node)> = n
                .kids
                .iter()
                .filter_map(|init| Some((shape.members[at][place(&init)?], &init.kids[0])))
                .collect();
            return self.compose(words, &fields);
        }
        let ty = Ty::with_args(name, args);
        let shape = self.layouts.shape(ty)?;
        let def = self.types.type_def(name);
        let mut fields = Vec::with_capacity(n.kids.len());
        for init in &n.kids {
            let Some(at) = def.and_then(|d| d.position(&init.val)) else {
                return internal(format!("no field `{}` in `{name}`", init.val));
            };
            fields.push((shape.members[at][0], &init.kids[0]));
        }
        self.compose(shape.nothing(), &fields)
    }

    /// A value of an enum.
    pub(super) fn variant(&mut self, n: &'a Node, full: &str, args: &'static [Ty]) -> R<Vec<Expr>> {
        let Some((_, owner, at)) = self.types.variant(full) else {
            return internal(format!("no variant `{full}`"));
        };
        let shape = self.layouts.shape(Ty::with_args(owner, args))?;
        let mut words = shape.nothing();
        words[0] = Expr::Const(at as i64);
        let fields: Vec<(Part, &'a Node)> =
            shape.members[at].iter().copied().zip(&n.kids).collect();
        self.compose(words, &fields)
    }

    /// Puts the values of the parts, given in the order they are written, into
    /// `words`.
    fn compose(&mut self, mut words: Vec<Expr>, fields: &[(Part, &'a Node)]) -> R<Vec<Expr>> {
        let mut values = Vec::new();
        let mut starts = Vec::with_capacity(fields.len());
        let mut guards = Vec::new();
        for (i, (part, n)) in fields.iter().enumerate() {
            let leaves = fields[i + 1..].iter().any(|(_, n)| can_leave(n));
            let more = self.after(&mut values, |s| {
                let mut more = s.value_of(n, part.ty)?;
                if leaves {
                    s.guard(&mut more, part.ty, &mut guards)?;
                }
                Ok(more)
            })?;
            starts.push(values.len());
            values.extend(more);
        }
        self.release(&guards)?;
        let in_order = fields.windows(2).all(|w| w[0].0.at <= w[1].0.at);
        if !in_order || fields.iter().any(|(p, _)| p.in_cell) {
            self.hold_all(&mut values);
        }
        for (i, (part, _)) in fields.iter().enumerate() {
            let end = starts.get(i + 1).copied().unwrap_or(values.len());
            let own = values[starts[i]..end].to_vec();
            if part.in_cell {
                words[part.at] = self.cell(own)?;
                continue;
            }
            for (k, v) in own.into_iter().enumerate() {
                words[part.at + k] = v;
            }
        }
        Ok(words)
    }

    /// `[a, b, c]` as a `vec`.
    fn list(&mut self, n: &'a Node) -> R<Expr> {
        let Some(elem) = self.ty(n)?.element() else {
            return internal("a list of no type");
        };
        if n.kids.is_empty() {
            return Ok(Expr::Text(String::new()));
        }
        let count = n.kids.len();
        let stride = self.layouts.stride(elem)?;
        let step = Expr::Const(8 * stride as i64);
        // What becomes a `dyn` lies in a cell of its own, with the table of its type.
        let has_objects = elem.any(&mut |t| matches!(t, Ty::Dyn(..)));
        if count >= MIN_COPIED && !has_objects && n.kids.iter().all(is_literal) {
            if let Ok(value) = evaluate(self.sigs, "", n, self.ty(n)?) {
                let mut cells = Vec::new();
                self.cells(&value, self.ty(n)?, &mut cells)?;
                if let Some(cell) = cells.pop() {
                    let data = Expr::Data(Box::new(cell));
                    return Ok(self.runtime("__copy_list", vec![data, step]));
                }
            }
        }
        let leaves = n.kids.iter().any(can_leave);
        let mut guards = Vec::new();
        // Those that are there when a later one leaves go away in the opposite order.
        let mut ready = Vec::new();
        if leaves && self.types.shows_end(elem) {
            for k in &n.kids {
                let mut values = self.value_of(k, elem)?;
                self.guard(&mut values, elem, &mut guards)?;
                ready.push(values);
            }
            self.release(&guards)?;
            guards.clear();
        }
        let leaves = leaves && ready.is_empty();
        let mut made = self.runtime("__new_list", vec![Expr::Const(count as i64), step]);
        self.hold(&mut made);
        let length = |s: &mut Self, len: usize| {
            s.out.push(Stmt::Poke {
                at: made.clone(),
                offset: 0,
                value: Expr::Const(len as i64),
            });
        };
        if leaves {
            length(self, 0);
            guards.push(self.vars.len());
            self.keep(vec![made.clone()], Ty::Vec(elem.leak()))?;
            self.is_half();
        } else {
            length(self, count);
        }
        let mut ready = ready.into_iter();
        for (i, k) in n.kids.iter().enumerate() {
            let values = match ready.next() {
                Some(values) => values,
                None => self.value_of(k, elem)?,
            };
            let at = Place::at(made.clone()).part(1 + i * stride, values.len());
            self.write(at, values)?;
            if leaves {
                length(self, i + 1);
            }
        }
        self.release(&guards)?;
        Ok(made)
    }

    /// `[value; count]` as a `vec`.
    fn repeated(&mut self, n: &'a Node) -> R<Expr> {
        let Some(elem) = self.ty(n)?.element() else {
            return internal("a list of no type");
        };
        let mut values = self.value_of(&n.kids[0], elem)?;
        for v in &mut values {
            self.hold(v);
        }
        if self.types.counted_in(elem).is_some() {
            let count = self.after(&mut values, |s| s.word(&n.kids[1]))?;
            values.push(count);
            values.extend(self.blame(n));
            return Ok(self.library("__repeat_own", Ty::leak_all(&[elem]), values));
        }
        let value = self.kept(values, elem)?;
        let mut words = vec![self.borrowed(value.place, elem)?];
        let count = self.after(&mut words, |s| s.word(&n.kids[1]))?;
        words.push(count);
        words.extend(self.blame(n));
        Ok(self.library("__repeat", Ty::leak_all(&[elem]), words))
    }

    /// Declares `name` as an array of the frame.
    pub(super) fn array(&mut self, name: &'a str, n: &'a Node, elem: Ty, len: u32) -> R<()> {
        let stride = self.layouts.stride(elem)?;
        let block = self.local(1 + len as usize * stride, false);
        let array = Expr::Addr(block, 0);
        let length = Expr::Const(i64::from(len));
        self.out.push(Stmt::Poke {
            at: array.clone(),
            offset: 0,
            value: length,
        });
        if n.kind == Kind::ArrayRepeat {
            let values = self.value_of(&n.kids[0], elem)?;
            for (k, value) in values.into_iter().enumerate() {
                self.out.push(Stmt::Fill {
                    local: block,
                    offset: 8 + 8 * k as i32,
                    count: len as usize,
                    step: 8 * stride as i32,
                    value,
                });
            }
        } else {
            for (i, k) in n.kids.iter().enumerate() {
                let values = self.value_of(k, elem)?;
                let at = Place::at(array.clone()).part(1 + i * stride, values.len());
                self.write(at, values)?;
            }
        }
        let mut array = array;
        if self.is_hot {
            self.hold(&mut array);
        }
        let place = Place::Words(vec![array]);
        let ty = Ty::Arr(elem.leak(), len);
        self.vars.push(super::Var::plain(name, ty, place));
        Ok(())
    }
}

/// What stands under a `&`.
fn looked_into(n: &Node) -> &Node {
    match n.kind {
        Kind::Ref => looked_into(&n.kids[0]),
        _ => n,
    }
}

/// Whether evaluating the node may change something.
pub(super) fn acts(n: &Node) -> bool {
    matches!(
        n.kind,
        Kind::Call | Kind::Assign | Kind::AssignIndex | Kind::AssignTuple
    ) || n.kids.iter().any(acts)
}

/// Whether the node is made of literals only.
fn is_literal(n: &Node) -> bool {
    match n.kind {
        Kind::Int | Kind::Float | Kind::Char | Kind::Bool | Kind::Str => true,
        Kind::Unary => is_literal(&n.kids[0]),
        _ => false,
    }
}
