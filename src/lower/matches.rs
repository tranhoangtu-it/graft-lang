//! `match`: finding the arm, and what its pattern binds.

use super::exprs::Spot;
use super::flow::Var;
use super::stmts::Want;
use super::values::Place;
use super::{internal, Lowerer, R};
use crate::ast::{Kind, Node};
use crate::check;
use crate::ir::{Bin, Expr, Stmt};
use crate::types::Ty;

impl<'a> Lowerer<'a> {
    pub(super) fn match_(&mut self, n: &'a Node, want: Option<&Want>) -> R<()> {
        let mark = self.vars.len();
        let value = &n.kids[0];
        let takes = value.kind != Kind::Ref && self.binds_owned(n)?;
        let mut spot = self.spot(value)?;
        // What lies in a heap cell stays there until an arm takes it.
        if takes && spot.owner.is_none() && matches!(spot.place, Place::Words(_)) {
            let ty = spot.ty;
            let values = self.take(spot)?;
            spot = self.kept(values, ty)?;
        }
        spot.place = self.steady_place(spot.place);
        // What the patterns are compared with.
        let mut key = match self.layouts.width(spot.ty)? {
            0 => Expr::Const(0),
            _ => spot.place.word(0),
        };
        let arms = &n.kids[1..];
        if arms.len() > 1 {
            key = self.steady(key);
        }
        let mut ways = Vec::with_capacity(arms.len());
        let mut tests = Vec::with_capacity(arms.len());
        for (i, arm) in arms.iter().enumerate() {
            let Some((body, patterns)) = arm.kids.split_last() else {
                return internal("an arm without a block");
            };
            // The arms cover every case, so the last one needs no test.
            tests.push(if i + 1 == arms.len() {
                None
            } else {
                self.test(patterns, &key, spot.ty)?
            });
            ways.push(self.way(|s| {
                let mark = s.vars.len();
                if let [pattern] = patterns {
                    s.bind(pattern, &spot, takes)?;
                }
                s.branch(body, want)?;
                s.leave(mark)
            })?);
        }
        self.meet(&mut ways)?;
        let mut rest = Vec::new();
        for ((stmts, _), test) in ways.into_iter().zip(tests).rev() {
            rest = match test {
                Some(test) => vec![Stmt::If(test, stmts, rest)],
                None => stmts,
            };
        }
        self.out.extend(rest);
        self.leave(mark)
    }

    /// Whether an arm takes over something that has one owner at a time.
    fn binds_owned(&self, n: &Node) -> R<bool> {
        for arm in &n.kids[1..] {
            for p in arm.kids.iter().filter(|p| p.kind == Kind::Pattern) {
                let whole = p.kids.is_empty() && p.target.get().is_none() && p.val != "_";
                if whole && self.layouts.is_owned(self.ty(p)?) {
                    return Ok(true);
                }
                for b in p.kids.iter().filter(|b| b.val != "_") {
                    if self.layouts.is_owned(self.ty(b)?) {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }

    /// Whether one of the patterns fits. None when that is certain.
    fn test(&mut self, patterns: &'a [Node], key: &Expr, ty: Ty) -> R<Option<Expr>> {
        let mut any: Option<Expr> = None;
        for p in patterns {
            let same = |v: i64| Expr::bin(Bin::Eq, key.clone(), Expr::Const(v));
            let fits = match p.kind {
                Kind::Pattern => {
                    let Some((full, _)) = self.target(p) else {
                        return Ok(None);
                    };
                    if let Some((_, _, at)) = self.types.variant(full) {
                        same(at as i64)
                    } else {
                        let value = self.constant(full)?.remove(0);
                        self.equal(ty, key.clone(), value)?
                    }
                }
                Kind::RangePattern => {
                    let end = |i: usize| check::literal(&p.kids[i]).unwrap_or(0);
                    let above = Expr::bin(Bin::Ge, key.clone(), Expr::Const(end(0)));
                    let below = Expr::bin(Bin::Le, key.clone(), Expr::Const(end(1)));
                    Expr::All(Box::new(above), Box::new(below))
                }
                Kind::Str => self.equal(ty, key.clone(), Expr::Text(p.val.clone()))?,
                Kind::Bool if p.val == "true" => key.clone(),
                Kind::Bool => key.clone().negated(),
                _ => match check::literal(p) {
                    Some(v) => same(v),
                    None => return internal("a pattern of no kind"),
                },
            };
            any = Some(match any {
                Some(before) => Expr::Any(Box::new(before), Box::new(fits)),
                None => fits,
            });
        }
        Ok(any)
    }

    /// Declares what the pattern binds.
    fn bind(&mut self, p: &'a Node, subject: &Spot, takes: bool) -> R<()> {
        if p.kind != Kind::Pattern || p.val == "_" {
            return Ok(());
        }
        let Some((full, _)) = self.target(p) else {
            let ty = self.ty(p)?;
            if let Ty::Ref(..) = ty {
                let place = subject.place.clone();
                self.vars.push(Var::plain(&p.val, subject.ty, place));
                return Ok(());
            }
            let values = if takes {
                self.take(subject.clone())?
            } else {
                self.read(subject.place.clone(), ty)?
            };
            return self.declare(&p.val, ty, values);
        };
        let Some((_, _, at)) = self.types.variant(full).filter(|_| !p.kids.is_empty()) else {
            return Ok(());
        };
        let shape = self.layouts.shape(subject.ty)?;
        let mut took = false;
        let mut left = Vec::new();
        for (b, part) in p.kids.iter().zip(&shape.members[at]) {
            if b.val == "_" {
                left.push(part);
                continue;
            }
            let ty = self.ty(b)?;
            let place = self.part(&subject.place, part);
            if let Ty::Ref(..) = ty {
                let place = self.steady_place(place);
                self.vars.push(Var::plain(&b.val, part.ty, place));
                continue;
            }
            let mut values = self.read(place, ty)?;
            if self.layouts.is_owned(ty) {
                took = true;
                if part.in_cell {
                    self.hold_all(&mut values);
                    let cell = subject.place.word(part.at);
                    let free = self.runtime("__free", vec![cell]);
                    self.out.push(Stmt::Do(free));
                }
            }
            self.declare(&b.val, ty, values)?;
        }
        if took {
            for part in left {
                if part.in_cell || self.layouts.is_owned(part.ty) {
                    self.drop_part(&subject.place, part)?;
                }
            }
            match subject.owner {
                Some((var, first)) => self.moved(var, first, shape.width),
                None => {
                    for word in &shape.owners {
                        let word = subject.place.part(*word, 1);
                        self.write(word, vec![Expr::Const(0)])?;
                    }
                }
            }
        }
        Ok(())
    }
}
