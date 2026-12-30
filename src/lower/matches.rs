//! `match`: finding the arm, and what its pattern binds.

use super::exprs::Spot;
use super::stmts::Want;
use super::values::Place;
use super::{internal, Lowerer, R};
use crate::ast::{self, Kind, Node};
use crate::check;
use crate::ir::{Bin, Expr, Stmt};
use crate::layout::Part;
use crate::types::{Ty, BIG};

impl<'a> Lowerer<'a> {
    pub(super) fn match_(&mut self, n: &'a Node, want: Option<&Want>) -> R<()> {
        let ends_block = std::mem::take(&mut self.ends_block);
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
        // The first word, which most patterns are about, is read once.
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
            let Some(body) = arm.kids.last() else {
                return internal("an arm without a block");
            };
            let patterns = ast::patterns(arm);
            let guard = ast::guard(arm);
            // The arms cover every case, so the last one needs no test.
            let test = if i + 1 == arms.len() {
                None
            } else {
                self.fits_any(patterns, &spot.place, spot.ty, &key)?
            };
            let mut before = None;
            ways.push(self.way(|s| {
                let mark = s.vars.len();
                if let [pattern] = patterns {
                    s.bind(pattern, &spot, takes)?;
                }
                if let Some(guard) = guard {
                    let cond = s.condition(&guard.kids[0])?;
                    before = Some((std::mem::take(&mut s.out), cond));
                    // The condition only looked. Now the arm has what its names stand for.
                    if let ([pattern], true) = (patterns, s.goes_with_arm(value, &spot)) {
                        if !ast::asks_for_elements(pattern) {
                            s.take_named(pattern, &spot)?;
                        }
                    }
                }
                s.branch(body, want)?;
                s.leave(mark)
            })?);
            tests.push((test, before));
        }
        self.meet(&mut ways)?;
        let mut rest = Vec::new();
        for ((stmts, _), (test, before)) in ways.into_iter().zip(tests).rev() {
            rest = match before {
                None => match test {
                    Some(test) => vec![Stmt::If(test, stmts, rest)],
                    None => stmts,
                },
                Some((before, cond)) => self.unless_done((before, cond), stmts, test, rest),
            };
        }
        self.out.extend(rest);
        let made = &self.vars[mark..];
        if ends_block && made.iter().any(|v| self.types.shows_end(v.ty)) {
            // What it is about goes away after the variables of the block.
            return Ok(());
        }
        self.leave(mark)
    }

    /// An arm with a condition: what comes `before` it, the condition, and `stmts` if it
    /// holds. If it does not, or if the pattern does not fit, the `rest` of the arms follows.
    fn unless_done(
        &mut self,
        (mut before, cond): (Vec<Stmt>, Expr),
        stmts: Vec<Stmt>,
        test: Option<Expr>,
        rest: Vec<Stmt>,
    ) -> Vec<Stmt> {
        let done = self.word_local();
        let mut yes = vec![Stmt::Set(done, Expr::Const(1))];
        yes.extend(stmts);
        before.push(Stmt::If(cond, yes, Vec::new()));
        let mut out = vec![Stmt::Set(done, Expr::Const(0))];
        match test {
            Some(test) => out.push(Stmt::If(test, before, Vec::new())),
            None => out.extend(before),
        }
        if !rest.is_empty() {
            let open = Expr::bin(Bin::Eq, Expr::Get(done), Expr::Const(0));
            out.push(Stmt::If(open, rest, Vec::new()));
        }
        out
    }

    /// Whether an arm takes over something that has one owner at a time.
    fn binds_owned(&self, n: &Node) -> R<bool> {
        for arm in &n.kids[1..] {
            for p in ast::patterns(arm) {
                if self.takes_over(p)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// The same for one pattern.
    fn takes_over(&self, p: &Node) -> R<bool> {
        if ast::asks_for_elements(p) {
            return Ok(false);
        }
        for b in ast::binding(p) {
            let is_name = b.val != "_" && self.target(b).is_none();
            if is_name && self.layouts.is_owned(self.ty(b)?) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    // ---- which arm ----------------------------------------------------------

    /// Whether one of the patterns fits. None when that is certain. `key` is the first word
    /// of the value.
    fn fits_any(
        &mut self,
        patterns: &'a [Node],
        place: &Place,
        ty: Ty,
        key: &Expr,
    ) -> R<Option<Expr>> {
        let mut any: Option<Expr> = None;
        for p in patterns {
            let Some(fits) = self.fits(p, place, ty, key)? else {
                return Ok(None);
            };
            any = Some(match any {
                Some(before) => Expr::Any(Box::new(before), Box::new(fits)),
                None => fits,
            });
        }
        Ok(any)
    }

    pub(super) fn fits(
        &mut self,
        p: &'a Node,
        place: &Place,
        ty: Ty,
        key: &Expr,
    ) -> R<Option<Expr>> {
        if ty == BIG && check::literal(p).is_some() | (p.kind == Kind::RangePattern) {
            return self.fits_big(p, key).map(Some);
        }
        if ty.is_wide() && (check::number(p, ty).is_some() || p.kind == Kind::RangePattern) {
            return self.fits_wide(p, ty, place).map(Some);
        }
        let same = |v: i64| Expr::bin(Bin::Eq, key.clone(), Expr::Const(v));
        Ok(Some(match p.kind {
            Kind::Bind => return Ok(None),
            Kind::OneOf => return self.fits_any(&p.kids, place, ty, key),
            Kind::Pattern if p.val == ast::LIST => {
                return self.elements_fit(p, ty, key).map(Some);
            }
            Kind::Pattern if ast::named(p).is_some() => {
                let what = &p.kids[1];
                return self.fits(what, place, ty, key);
            }
            Kind::Pattern => {
                let at = match self.target(p) {
                    None if p.kids.is_empty() => return Ok(None),
                    None => 0,
                    Some((full, _)) => match self.types.variant(full) {
                        Some((_, _, at)) => at,
                        None if self.types.type_def(full).is_some() => 0,
                        None => {
                            let mut value = self.constant(full)?;
                            let value = match self.layouts.width(ty)? {
                                1 => value.remove(0),
                                _ => self.boxed(value)?.address()?,
                            };
                            let word = self.borrowed(place.clone(), ty)?;
                            return self.equal(ty, word, value).map(Some);
                        }
                    },
                };
                // A tuple has no word that says what it is.
                let mut all = self.parts_of(ty, at)?.0.then(|| same(at as i64));
                for (k, part) in &self.inside(p, ty)? {
                    let place = self.part(place, part);
                    let (place, ty) = self.where_lent(k, place, part.ty)?;
                    let key = match self.layouts.width(ty)? {
                        0 => Expr::Const(0),
                        _ => place.word(0),
                    };
                    let Some(fits) = self.fits(k, &place, ty, &key)? else {
                        continue;
                    };
                    all = Some(match all {
                        Some(before) => Expr::All(Box::new(before), Box::new(fits)),
                        None => fits,
                    });
                }
                return Ok(all);
            }
            Kind::RangePattern => {
                let end = |i: usize| check::literal(&p.kids[i]).unwrap_or(0);
                let above = Expr::bin(Bin::Ge, key.clone(), Expr::Const(end(0)));
                let below = Expr::bin(Bin::Le, key.clone(), Expr::Const(end(1)));
                Expr::All(Box::new(above), Box::new(below))
            }
            Kind::Str => self.equal(ty, key.clone(), Expr::Text(p.val.clone()))?,
            Kind::Char if ty == Ty::String => {
                self.equal(ty, key.clone(), Expr::Text(p.val.clone()))?
            }
            Kind::Bool if p.val == "true" => key.clone(),
            Kind::Bool => key.clone().negated(),
            _ => match check::literal(p) {
                Some(v) => same(v),
                None => return internal("a pattern of no kind"),
            },
        }))
    }

    /// Whether a number of any size is the one, or one of those, that the pattern names.
    fn fits_big(&mut self, p: &Node, key: &Expr) -> R<Expr> {
        let mut beside = |op: Bin, end: &Node| match check::literal(end) {
            Some(v) => {
                let words = vec![key.clone(), Expr::Const(v)];
                let order = self.runtime("__order_beside", words);
                Ok(Expr::bin(op, order, Expr::Const(0)))
            }
            None => internal("a pattern of no kind"),
        };
        if p.kind != Kind::RangePattern {
            return beside(Bin::Eq, p);
        }
        let above = beside(Bin::Ge, &p.kids[0])?;
        let below = beside(Bin::Le, &p.kids[1])?;
        Ok(Expr::All(Box::new(above), Box::new(below)))
    }

    /// Whether the type is an enum, and what its variant `at` holds, or the parts of a tuple.
    fn parts_of(&self, ty: Ty, at: usize) -> R<(bool, Vec<Part>)> {
        let shape = self.layouts.shape(ty)?;
        Ok(match shape.is_enum {
            true => (true, shape.members[at].clone()),
            false => (false, shape.members.iter().map(|m| m[0]).collect()),
        })
    }

    // ---- what a pattern binds -----------------------------------------------

    /// Declares what the pattern binds.
    fn bind(&mut self, p: &'a Node, subject: &Spot, takes: bool) -> R<()> {
        if !takes || !self.takes_over(p)? {
            return self.bind_seen(p, &subject.place, subject.ty);
        }
        if self.types.shows_end(subject.ty) {
            return self.take_named(p, subject);
        }
        if p.kids.is_empty() {
            let values = self.take(subject.clone())?;
            return self.declare_all(&p.val, subject.ty, values);
        }
        self.take_apart(p, &subject.place, subject.ty)?;
        // Every part of it has gone somewhere.
        match subject.owner {
            Some((var, first)) => {
                let width = self.layouts.width(subject.ty)?;
                self.moved(var, first, width);
            }
            None => {
                for word in self.layouts.owners(subject.ty)? {
                    let word = subject.place.part(word, 1);
                    self.write(word, vec![Expr::Const(0)])?;
                }
            }
        }
        Ok(())
    }

    /// The variant that a pattern is about.
    fn variant_of(&self, p: &Node) -> usize {
        let full = self.target(p).map(|(full, _)| full);
        let variant = full.and_then(|full| self.types.variant(full));
        variant.map_or(0, |(_, _, at)| at)
    }

    /// The parts that own something and that a pattern leaves out with `..`; `inside` are the
    /// others.
    pub(super) fn unnamed(&self, p: &Node, ty: Ty, inside: &[(&Node, Part)]) -> R<Vec<Part>> {
        let (_, mut parts) = self.parts_of(ty, self.variant_of(p))?;
        parts.retain(|part| {
            let is_owned = part.in_cell || self.layouts.is_owned(part.ty);
            is_owned && !inside.iter().any(|(_, named)| named.at == part.at)
        });
        Ok(parts)
    }

    /// The parts that a pattern has patterns for, each with its place in the value.
    pub(super) fn inside(&self, p: &'a Node, ty: Ty) -> R<Vec<(&'a Node, Part)>> {
        let at = self.variant_of(p);
        let (_, parts) = self.parts_of(ty, at)?;
        let names = match ty {
            Ty::Named(name, _) => self.types.type_def(name).map(|d| d.names_inside(at)),
            _ => None,
        };
        let inner = ast::inner_patterns(p, &names.unwrap_or_else(|| vec![""; parts.len()]));
        Ok(inner
            .into_iter()
            .filter_map(|(i, k)| Some((k, *parts.get(i)?)))
            .collect())
    }

    /// Names for what stays where it is.
    pub(super) fn bind_seen(&mut self, p: &'a Node, place: &Place, ty: Ty) -> R<()> {
        if p.val == ast::LIST && p.kind == Kind::Pattern {
            return self.bind_elements(p, place, ty);
        }
        let is_name = matches!(p.kind, Kind::Bind | Kind::Pattern) && p.kids.is_empty();
        if is_name && self.target(p).is_none() {
            if p.val == "_" {
                return Ok(());
            }
            let seen = self.ty(p)?;
            let place = self.steady_place(place.clone());
            let place = self.lent_there(ty, place)?;
            return self.declare_seen(&p.val, seen, place, Self::name_place);
        }
        if p.kind != Kind::Pattern || p.kids.is_empty() {
            return Ok(());
        }
        if let Some((name, what)) = ast::named(p) {
            self.bind_seen(name, place, ty)?;
            return self.bind_seen(what, place, ty);
        }
        for (k, part) in self.inside(p, ty)? {
            let place = self.part(place, &part);
            let (place, ty) = self.where_lent(k, place, part.ty)?;
            self.bind_seen(k, &place, ty)?;
        }
        Ok(())
    }

    /// Where the value is that the pattern `p` looks into, and its type: what was lent is
    /// somewhere else.
    fn where_lent(&mut self, p: &Node, place: Place, ty: Ty) -> R<(Place, Ty)> {
        // A literal, as in `some(0)`, is compared with the value that was lent, not with where
        // it is.
        let is_plain = p.kind == Kind::Pattern && p.kids.is_empty() && self.target(p).is_none();
        let is_name = p.kind == Kind::Bind || is_plain;
        match ty {
            Ty::Ref(inner, _) if !is_name => Ok((self.lent_there(ty, place)?, *inner)),
            _ => Ok((place, ty)),
        }
    }

    /// Where a part of type `ty` is that lies at `place`: if it was lent, its address does.
    pub(super) fn lent_there(&mut self, ty: Ty, place: Place) -> R<Place> {
        match ty {
            Ty::Ref(..) => {
                let word = self.steady(place.word(0));
                self.place_of(word, ty)
            }
            _ => Ok(place),
        }
    }

    /// Takes everything out of a value: what has a name goes to a variable, and the rest is
    /// freed.
    pub(super) fn take_apart(&mut self, p: &'a Node, place: &Place, ty: Ty) -> R<()> {
        let is_name = matches!(p.kind, Kind::Bind | Kind::Pattern) && p.kids.is_empty();
        if is_name && self.target(p).is_none() && p.val != "_" {
            let mut values = self.read(place.clone(), ty)?;
            self.hold_all(&mut values);
            return self.declare_all(&p.val, ty, values);
        }
        if p.kind != Kind::Pattern || p.kids.is_empty() {
            return self.drop_value(place, ty);
        }
        if let Some((name, what)) = ast::named(p) {
            // What is taken over has a name as a whole only.
            if !self.layouts.is_owned(ty) {
                self.take_apart(what, place, ty)?;
            }
            return self.take_apart(name, place, ty);
        }
        let inside = self.inside(p, ty)?;
        for part in self.unnamed(p, ty, &inside)? {
            self.drop_part(place, &part)?;
        }
        for (k, part) in inside {
            if !part.in_cell {
                let place = self.part(place, &part);
                self.take_apart(k, &place, part.ty)?;
                continue;
            }
            let cell = self.steady(place.word(part.at));
            self.take_apart(k, &Place::at(cell.clone()), part.ty)?;
            let free = self.runtime("__free", vec![cell]);
            self.out.push(Stmt::Do(free));
        }
        Ok(())
    }
}
