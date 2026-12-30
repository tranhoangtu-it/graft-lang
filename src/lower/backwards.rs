//! Chains gone through from the last value on, as `rev` and `rposition` do: where the values
//! come from is turned round, and the functions of the chain are called for the last one first.

use std::rc::Rc;

use super::lazy::{of_list, through, Lazy};
use super::{add, internal, Lowerer, R};
use crate::ast::{Kind, Node};
use crate::check;
use crate::ir::{Bin, Expr, Local, Stmt};
use crate::types::Ty;

impl<'a> Lowerer<'a> {
    /// The same values as those of `open` or `source`, from the last one on.
    pub(super) fn open_back(&mut self, n: &'a Node) -> R<Rc<Lazy>> {
        let n = through(n);
        let called = self.target(n).filter(|_| n.kind == Kind::Call);
        let called = called.and_then(|(name, types)| {
            let function = name.strip_prefix("std::iter::").or_else(|| of_list(name))?;
            Some((function, types))
        });
        let Some((function, types)) = called.filter(|_| check::is_loud(n, self.sigs)) else {
            return self.source_back(n).map(Rc::new);
        };
        if function == "rev" {
            return self.open(&n.kids[0]);
        }
        let is_seen = matches!(self.target(n), Some((name, _)) if name.ends_with("_seen"));
        let of = match is_seen {
            true => Rc::new(self.places_in(&n.kids[0], true)?),
            false => self.open_back(&n.kids[0])?,
        };
        Ok(Rc::new(match function {
            "chain" => {
                let last = self.open_back(&n.kids[1])?;
                let is_second = self.zero();
                Lazy::Chain {
                    a: last,
                    b: of,
                    is_second,
                }
            }
            // The longer side gives up its last values before the first pair is made.
            "zip" => {
                let other = self.open_back(&n.kids[1])?;
                let first = self.values_of(self.ty(&n.kids[0])?)?;
                let second = self.values_of(self.ty(&n.kids[1])?)?;
                let [mut a, mut b] = [self.known_size(&of)?, self.known_size(&other)?];
                self.hold(&mut a);
                self.hold(&mut b);
                let [left, left_beside] = [self.word_local(), self.word_local()];
                self.set(left, Expr::bin(Bin::Sub, a.clone(), b.clone()));
                self.set(left_beside, Expr::bin(Bin::Sub, b, a));
                self.not_below_none(left);
                self.not_below_none(left_beside);
                let zip = Lazy::Zip {
                    a: Rc::new(Lazy::Skip { of, left }),
                    b: other.clone(),
                    first,
                };
                Lazy::After {
                    of: Rc::new(zip),
                    other,
                    second,
                    left: left_beside,
                }
            }
            // The last one that `step_by` gives is where the steps of the other direction begin.
            "step_by" => {
                let count = self.known_size(&of)?;
                let stage = self.stage_after(n, function, types, of)?;
                let Lazy::StepBy { of, n: by, .. } = stage else {
                    return internal("no steps");
                };
                let mut before = self.operation("%", Ty::I64, add(count, -1), by.clone(), 0)?;
                self.hold(&mut before);
                let left = self.word_local();
                self.set(left, before);
                self.not_below_none(left);
                Lazy::StepBy {
                    of: Rc::new(Lazy::Skip { of, left }),
                    n: by,
                    has_begun: self.zero(),
                }
            }
            // The first of them are the last here.
            "take" | "skip" => {
                let count = self.known_size(&of)?;
                let some = self.number_in(&n.kids[1])?;
                let left = self.word_local();
                self.set(left, Expr::bin(Bin::Sub, count, Expr::Get(some)));
                self.not_below_none(left);
                match function {
                    "take" => Lazy::Skip { of, left },
                    _ => Lazy::Take { of, left },
                }
            }
            "enumerate" => {
                let count = self.known_size(&of)?;
                let i = self.word_local();
                self.set(i, add(count, -1));
                Lazy::Enumerate { of, i, step: -1 }
            }
            _ => self.stage_after(n, function, types, of)?,
        }))
    }

    /// Makes a number of values that is less than 0 none at all.
    fn not_below_none(&mut self, count: Local) {
        let is_below = Expr::bin(Bin::Lt, Expr::Get(count), Expr::Const(0));
        let none = vec![Stmt::Set(count, Expr::Const(0))];
        self.out.push(Stmt::If(is_below, none, Vec::new()));
    }

    /// A list or a range from its end on. The list stays until the statement is over.
    fn source_back(&mut self, n: &'a Node) -> R<Lazy> {
        let ty = self.ty(n)?.target();
        let from_last = |first: Expr, count: Expr, step: Expr| {
            let more = Expr::bin(Bin::Mul, add(count, -1), step);
            Expr::bin(Bin::Add, first, more)
        };
        if ty.is_range() {
            let spot = self.spot(n)?;
            let words = self.steady_place(spot.place).words(3);
            let [x, left] = [self.word_local(), self.word_local()];
            self.set(left, words[2].clone());
            let mut step = words[1].clone();
            self.hold(&mut step);
            self.set(
                x,
                from_last(words[0].clone(), Expr::Get(left), step.clone()),
            );
            return Ok(Lazy::Numbers {
                x,
                step: Expr::bin(Bin::Sub, Expr::Const(0), step),
                left: Some(left),
            });
        }
        let elem = self.values_of(ty)?;
        let step = 8 * self.layouts.stride(elem)? as i64;
        let list = match self.is_chain(n)? {
            true => self.collected(n)?,
            false => {
                let spot = self.spot(n)?;
                self.as_list(spot)?
            }
        };
        let list = self.steady(list);
        let mut len = list.clone().load(0);
        self.hold(&mut len);
        let first = add(list, 8);
        let at = self.word_local();
        self.set(at, from_last(first.clone(), len.clone(), Expr::Const(step)));
        let mut end = add(first, -step);
        self.hold(&mut end);
        Ok(Lazy::List {
            at,
            end,
            step: -step,
            stays: true,
            len,
        })
    }

    /// How many values are still to come, if that is known before one is asked for.
    fn size_of(&mut self, lazy: &Lazy) -> Option<Expr> {
        let lesser = |s: &mut Self, a: Expr, b: Expr| {
            let least = s.word_local();
            s.set(least, a);
            let is_less = Expr::bin(Bin::Lt, b.clone(), Expr::Get(least));
            s.out
                .push(Stmt::If(is_less, vec![Stmt::Set(least, b)], Vec::new()));
            Expr::Get(least)
        };
        match lazy {
            Lazy::List { len, .. } | Lazy::Places { len, .. } => Some(len.clone()),
            Lazy::Numbers { left, .. } => left.map(Expr::Get),
            Lazy::Map { of, .. }
            | Lazy::Enumerate { of, .. }
            | Lazy::Inspect { of, .. }
            | Lazy::After { of, .. } => self.size_of(of),
            Lazy::Zip { a, b, .. } => match (self.size_of(a), self.size_of(b)) {
                (Some(a), Some(b)) => Some(lesser(self, a, b)),
                (a, b) => a.or(b),
            },
            Lazy::Take { of, left } => Some(match self.size_of(of) {
                Some(all) => lesser(self, all, Expr::Get(*left)),
                None => Expr::Get(*left),
            }),
            Lazy::Skip { of, left } => {
                let all = self.size_of(of)?;
                let skipped = lesser(self, all.clone(), Expr::Get(*left));
                Some(Expr::bin(Bin::Sub, all, skipped))
            }
            Lazy::Chain { a, b, .. } => {
                let first = self.size_of(a)?;
                let second = self.size_of(b)?;
                Some(Expr::bin(Bin::Add, first, second))
            }
            Lazy::StepBy { of, n, .. } => {
                let all = Expr::bin(Bin::Add, self.size_of(of)?, add(n.clone(), -1));
                self.operation("/", Ty::I64, all, n.clone(), 0).ok()
            }
            _ => None,
        }
    }

    pub(super) fn known_size(&mut self, lazy: &Lazy) -> R<Expr> {
        self.size_of(lazy)
            .map_or_else(|| internal("a chain of a size nobody knows"), Ok)
    }
}
