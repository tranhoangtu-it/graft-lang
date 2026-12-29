//! Places, and values that are still to be evaluated.

use super::{add, internal, Lowerer, R};
use crate::ir::{Bin, Expr, Local, Stmt};
use crate::layout::Part;
use crate::types::Ty;

/// Where a value is.
#[derive(Clone, Debug)]
pub(super) enum Place {
    /// Its words, one expression each. For a variable these are its locals.
    Words(Vec<Expr>),
    /// Consecutive words starting `offset` bytes after the address `base`.
    Memory { base: Expr, offset: i32 },
}

impl Place {
    pub(super) fn at(base: Expr) -> Place {
        match base {
            Expr::Addr(l, offset) => Place::Memory {
                base: Expr::Addr(l, 0),
                offset,
            },
            base => Place::Memory { base, offset: 0 },
        }
    }

    /// `width` words of the value, from word `at` on.
    pub(super) fn part(&self, at: usize, width: usize) -> Place {
        match self {
            Place::Words(words) => Place::Words(words[at..at + width].to_vec()),
            Place::Memory { base, offset } => Place::Memory {
                base: base.clone(),
                offset: offset + 8 * at as i32,
            },
        }
    }

    pub(super) fn word(&self, i: usize) -> Expr {
        match self {
            Place::Words(words) => words[i].clone(),
            Place::Memory { base, offset } => base.clone().load(offset + 8 * i as i32),
        }
    }

    /// The first `width` words. The place must be steady for more than one.
    pub(super) fn words(&self, width: usize) -> Vec<Expr> {
        (0..width).map(|i| self.word(i)).collect()
    }

    pub(super) fn address(&self) -> R<Expr> {
        match self {
            Place::Memory {
                base: Expr::Addr(l, first),
                offset,
            } => Ok(Expr::Addr(*l, first + offset)),
            Place::Memory { base, offset } => Ok(add(base.clone(), i64::from(*offset))),
            Place::Words(_) => internal("the address of a value in locals"),
        }
    }
}

/// Whether reading the expression twice costs nothing and gives the same.
fn is_steady(e: &Expr) -> bool {
    matches!(
        e,
        Expr::Const(_)
            | Expr::Get(_)
            | Expr::Addr(..)
            | Expr::Text(_)
            | Expr::Data(_)
            | Expr::Table(_)
    )
}

/// The word locals the statements write to.
fn written(stmts: &[Stmt], to: &mut Vec<Local>) {
    for s in stmts {
        match s {
            Stmt::Set(l, _) => to.push(*l),
            Stmt::If(_, yes, no) => {
                written(yes, to);
                written(no, to);
            }
            Stmt::Loop { body, next, .. } => {
                written(body, to);
                written(next, to);
            }
            _ => {}
        }
    }
}

impl Lowerer<'_> {
    // ---- pending values ---------------------------------------------------

    /// Lowers something that is evaluated after `pending`. If that takes
    /// statements, the values they could affect are worked out before them.
    pub(super) fn after<X>(
        &mut self,
        pending: &mut [Expr],
        lower: impl FnOnce(&mut Self) -> R<X>,
    ) -> R<X> {
        let before = std::mem::take(&mut self.out);
        let result = lower(self);
        let stmts = std::mem::replace(&mut self.out, before);
        let result = result?;
        if !stmts.is_empty() {
            self.settle(pending, &stmts);
            self.out.extend(stmts);
        }
        Ok(result)
    }

    /// Evaluates now, in order, every value that the statements could affect.
    fn settle(&mut self, pending: &mut [Expr], stmts: &[Stmt]) {
        let mut locals = None;
        for v in pending {
            if self.is_affected(v, stmts, &mut locals) {
                self.hold(v);
            }
        }
    }

    fn is_affected(&self, e: &Expr, stmts: &[Stmt], locals: &mut Option<Vec<Local>>) -> bool {
        match e {
            Expr::Const(_)
            | Expr::Addr(..)
            | Expr::FnValue(_)
            | Expr::InnerValue(_)
            | Expr::InnerCode(_)
            | Expr::Text(_)
            | Expr::Data(_)
            | Expr::Table(_)
            | Expr::Site => false,
            Expr::Get(l) => locals
                .get_or_insert_with(|| {
                    let mut to = Vec::new();
                    written(stmts, &mut to);
                    to
                })
                .contains(l),
            Expr::Load(at, _) if matches!(**at, Expr::Addr(l, _) if self.frozen[l]) => false,
            Expr::Un(_, e) => self.is_affected(e, stmts, locals),
            Expr::Bin(_, l, r) | Expr::All(l, r) | Expr::Any(l, r) => {
                self.is_affected(l, stmts, locals) || self.is_affected(r, stmts, locals)
            }
            _ => true,
        }
    }

    /// Evaluates a value now, into a local of its own.
    pub(super) fn hold(&mut self, value: &mut Expr) {
        let t = self.word_local();
        let value = std::mem::replace(value, Expr::Get(t));
        self.set(t, value);
    }

    /// The same value as an expression that can be read more than once.
    pub(super) fn steady(&mut self, mut value: Expr) -> Expr {
        if !is_steady(&value) {
            self.hold(&mut value);
        }
        value
    }

    /// Evaluates now what is more than a constant or a local.
    pub(super) fn hold_all(&mut self, values: &mut [Expr]) {
        for v in values {
            if !is_steady(v) {
                self.hold(v);
            }
        }
    }

    /// The same place, which can then be read more than once.
    pub(super) fn steady_place(&mut self, place: Place) -> Place {
        match place {
            Place::Words(mut words) => {
                self.hold_all(&mut words);
                Place::Words(words)
            }
            Place::Memory { mut base, offset } => {
                if !is_steady(&base) || self.is_hot && matches!(base, Expr::Addr(..)) {
                    self.hold(&mut base);
                }
                Place::Memory { base, offset }
            }
        }
    }

    pub(super) fn set(&mut self, local: Local, value: Expr) {
        if self.in_frame(&value) {
            self.framed.insert(local);
        }
        self.out.push(Stmt::Set(local, value));
    }

    /// Whether the value may be an address in this function's frame.
    pub(super) fn in_frame(&self, e: &Expr) -> bool {
        match e {
            Expr::Addr(..) => true,
            Expr::Get(l) => self.framed.contains(l),
            Expr::Elem { base, .. } => self.in_frame(base),
            Expr::Bin(Bin::Add | Bin::Sub, l, r) => self.in_frame(l) || self.in_frame(r),
            _ => false,
        }
    }

    // ---- reading and writing ----------------------------------------------

    /// The words of a value of type `ty`.
    pub(super) fn read(&mut self, place: Place, ty: Ty) -> R<Vec<Expr>> {
        let width = self.layouts.width(ty)?;
        Ok(match place {
            Place::Words(words) => words,
            Place::Memory { base, .. } if width == 0 => {
                self.reach(base);
                Vec::new()
            }
            place if width > 1 => self.steady_place(place).words(width),
            place => place.words(width),
        })
    }

    /// Stores a value. Its words are evaluated before the address.
    pub(super) fn write(&mut self, place: Place, mut values: Vec<Expr>) -> R<()> {
        match place {
            Place::Words(words) => {
                let locals = words
                    .iter()
                    .map(|w| match w {
                        Expr::Get(l) => Ok(*l),
                        _ => internal("this is not a variable"),
                    })
                    .collect::<R<Vec<Local>>>()?;
                let overlaps = values.iter().enumerate().any(|(i, v)| {
                    let mut hit = false;
                    v.locals(&mut |l| hit |= locals[..i].contains(&l));
                    hit
                });
                if overlaps {
                    for v in &mut values {
                        if !matches!(v, Expr::Const(_)) {
                            self.hold(v);
                        }
                    }
                }
                for (l, v) in locals.into_iter().zip(values) {
                    self.set(l, v);
                }
            }
            Place::Memory { base, .. } if values.is_empty() => self.reach(base),
            Place::Memory { base, offset } => {
                let base = if values.len() > 1 {
                    self.hold_calls(&mut values);
                    self.steady(base)
                } else {
                    base
                };
                for (i, value) in values.into_iter().enumerate() {
                    self.out.push(Stmt::Store {
                        at: base.clone(),
                        offset: offset + 8 * i as i32,
                        value,
                    });
                }
            }
        }
        Ok(())
    }

    /// Works out where a value without words is, although there is nothing to read or
    /// write: an index may be out of range, and a key may be new to its map.
    fn reach(&mut self, address: Expr) {
        self.discard(vec![address]);
    }

    /// Evaluates now what stores between the values could affect.
    pub(super) fn hold_calls(&mut self, values: &mut [Expr]) {
        let none = Some(Vec::new());
        for v in values {
            if self.is_affected(v, &[], &mut none.clone()) {
                self.hold(v);
            }
        }
    }

    /// Puts a value into a block of the frame that is written only here.
    pub(super) fn boxed(&mut self, values: Vec<Expr>) -> R<Place> {
        let block = self.local(values.len().max(1), true);
        let place = Place::at(Expr::Addr(block, 0));
        self.write(place.clone(), values)?;
        Ok(place)
    }

    /// The word that stands for a value of type `ty` that is only looked at: the
    /// value itself when it is one word, else its address.
    pub(super) fn borrowed(&mut self, place: Place, ty: Ty) -> R<Expr> {
        match (place, self.layouts.width(ty)?) {
            (place, 0) => {
                if let Place::Memory { base, .. } = place {
                    self.reach(base);
                }
                Ok(Expr::Const(0))
            }
            // Handed on, not copied: it can be as large as the expression in the source.
            (Place::Words(mut words), 1) => Ok(words.swap_remove(0)),
            (place, 1) => Ok(place.word(0)),
            (Place::Words(words), _) => self.boxed(words)?.address(),
            (place, _) => place.address(),
        }
    }

    /// Where a value is that `word` stands for, see `borrowed`.
    pub(super) fn lent(&self, word: Expr, ty: Ty) -> R<Place> {
        Ok(if self.layouts.width(ty)? == 1 {
            Place::Words(vec![word])
        } else {
            Place::at(word)
        })
    }

    /// Where a part of a struct or a variant is.
    pub(super) fn part(&self, whole: &Place, part: &Part) -> Place {
        if part.in_cell {
            Place::at(whole.word(part.at))
        } else {
            whole.part(part.at, part.width)
        }
    }

    /// Moves a value into a heap cell of its own and returns the address.
    pub(super) fn cell(&mut self, mut values: Vec<Expr>) -> R<Expr> {
        let bytes = Expr::Const(8 * values.len().max(1) as i64);
        let address = self.after(&mut values, |s| {
            let mut address = s.runtime("__alloc", vec![bytes]);
            s.hold(&mut address);
            Ok(address)
        })?;
        self.write(Place::at(address.clone()), values)?;
        Ok(address)
    }
}
