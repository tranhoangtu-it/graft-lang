//! Variables, and who frees what they own.
//!
//! A word that owns something is either dead, when what it held was moved away on
//! every way to the current point, or it holds a value or zero, and freeing zero
//! does nothing. Where ways meet that do not agree, the word is set to zero on
//! those where it is dead.

use std::collections::HashSet;
use std::rc::Rc;

use super::doors::Hidden;
use super::lazy::Lazy;
use super::stmts::Want;
use super::values::Place;
use super::{internal, Lowerer, R};
use crate::ast::{Kind, Node};
use crate::instance::Glue;
use crate::ir::{Bin, Expr, Local, Stmt};
use crate::layout::Part;
use crate::types::Ty;

pub(super) struct Var<'a> {
    /// Empty for a value without a name.
    pub(super) name: &'a str,
    /// The type of the value; for a borrow, of what it borrows.
    pub(super) ty: Ty,
    pub(super) place: Place,
    /// The words that can own something. None for a borrow.
    pub(super) owners: Vec<usize>,
    /// A parameter that is a borrow: what it stands for belongs to the caller.
    pub(super) is_lent: bool,
    /// The rest of a list a loop takes apart: the words are the list and the first
    /// position that is still in it.
    pub(super) is_rest: bool,
    /// A part of a list that is lent: the words are where its length is as long as that lasts,
    /// and what was there before.
    pub(super) is_part: bool,
    /// The statement of its block that is the last one to use such a part.
    pub(super) until: Option<usize>,
    /// It stands for one place after the other: this holds the word that is the current one,
    /// as a value of this type.
    pub(super) cursor: Option<(Local, Ty)>,
    /// The part of a list or of a text that such a variable stands for now, if that is what it
    /// stands for: an own copy of what is in there, which owns nothing of that. Zero if there is
    /// none. The type says how to free it.
    pub(super) part: Option<(Local, Ty)>,
    /// It stands for a chain, which is no value.
    pub(super) lazy: Option<Rc<Lazy>>,
    /// It was declared without a value.
    pub(super) is_unset: bool,
    /// The parameter that it is a part of, as in `fn f((a, b): (A, B))`.
    pub(super) of_param: Option<usize>,
    /// It holds what is there of a value while the rest is worked out.
    pub(super) is_half: bool,
    /// It belongs to a chain, which is gone when all its values were asked for.
    pub(super) is_of_chain: bool,
}

impl<'a> Var<'a> {
    /// A variable that owns nothing.
    pub(super) fn plain(name: &'a str, ty: Ty, place: Place) -> Var<'a> {
        Var {
            name,
            ty,
            place,
            owners: Vec::new(),
            is_lent: false,
            is_rest: false,
            is_part: false,
            until: None,
            cursor: None,
            part: None,
            lazy: None,
            is_unset: false,
            of_param: None,
            is_half: false,
            is_of_chain: false,
        }
    }
}

/// An owning word: the variable and the word in it.
type Owner = (usize, usize);

/// What holds at the current point.
#[derive(Clone, Default, PartialEq)]
pub(super) struct Flow {
    pub(super) dead: Vec<Owner>,
    /// What was moved away on some of the ways here, and is zero after those.
    pub(super) maybe: Vec<Owner>,
    /// Nothing gets here.
    pub(super) stopped: bool,
}

pub(super) struct Loop<'a> {
    pub(super) label: &'a str,
    /// Where the value goes that a `break` gives.
    pub(super) want: Option<Want>,
    /// How many variables there are outside of it.
    pub(super) vars: usize,
    /// What is dead whenever a round starts.
    pub(super) dead: Vec<Owner>,
    /// What can be zero when a round starts or the loop is over.
    pub(super) maybe: Vec<Owner>,
    pub(super) hidden: Hidden,
    /// Whether a `break` leaves it.
    pub(super) broken: bool,
}

/// One of several ways: its statements and what holds after them.
pub(super) type Way = (Vec<Stmt>, Flow);

/// The variable an expression names a field of. An element of a list has an
/// address whatever holds the list.
pub(super) fn root(n: &Node) -> Option<&str> {
    match n.kind {
        Kind::Var => Some(n.val.split('.').next().unwrap_or(&n.val)),
        Kind::Field | Kind::Ref => root(&n.kids[0]),
        Kind::Unary if n.val == "*" => root(&n.kids[0]),
        _ => None,
    }
}

/// Whether a variable comes to stand for another place that is only looked at.
fn has_cursor(n: &Node) -> bool {
    let is_lent = |k: &Node| k.kind == Kind::Ref && k.val == "&";
    n.kind == Kind::Assign && n.kids.iter().any(is_lent) || n.kids.iter().any(has_cursor)
}

/// Collects the variables that parts of are looked at by such a variable.
pub(super) fn looked_into<'a>(body: &'a Node, names: &mut HashSet<&'a str>) {
    fn collect<'a>(n: &'a Node, names: &mut HashSet<&'a str>) {
        if n.kind == Kind::Match {
            names.extend(n.kids.first().and_then(root));
        }
        n.kids.iter().for_each(|k| collect(k, names));
    }
    if has_cursor(body) {
        collect(body, names);
    }
}

/// Collects the variables that a `match`, a lambda or another variable changes in place.
pub(super) fn changed_in_place<'a>(n: &'a Node, names: &mut HashSet<&'a str>) {
    let lent = match n.kind {
        Kind::Match => n.kids.first(),
        Kind::Let | Kind::LetMut | Kind::LetTuple => n.kids.get(1),
        _ => None,
    };
    // `let mut at = &list;` and `at = &other;`
    if let (Kind::LetMut | Kind::Assign, Some(place)) = (n.kind, n.kids.last()) {
        names.extend(root(place).filter(|_| place.kind == Kind::Ref));
    }
    if let Some(lent) = lent.filter(|l| l.kind == Kind::Ref && l.val == "&mut") {
        names.extend(root(lent));
    }
    // What gives a place in what it was lent, or a place itself as a value.
    let gives_place = |n: &Node| {
        n.ty.get()
            .is_some_and(|t| t.any(&mut |t| matches!(t, Ty::Ref(..))))
    };
    // `c[i] = x` for a type with an `index_mut` is such a call as well.
    let is_call = n.kind == Kind::Call || crate::check::is_own_element(n);
    if is_call && gives_place(n) {
        names.extend(n.kids.iter().filter_map(root));
    } else if n.kind == Kind::Call {
        // What goes on after a chain that took some of its values.
        let function = match n.target.get() {
            Some(Ty::Named(name, _)) => name,
            _ => "",
        };
        if function.starts_with("std::iter::") {
            let first = usize::from(matches!(
                function,
                "std::iter::by_ref" | "std::iter::next" | "std::iter::peek" | "std::iter::next_if"
            ));
            let lent = n.kids.iter().enumerate();
            let stays =
                |k: &Node| matches!(k.target.get(), Some(Ty::Named(crate::check::IN_PLACE, _)));
            let lent = lent.filter(|(i, k)| *i < first || k.kind == Kind::Ref || stays(k));
            names.extend(lent.filter_map(|(_, k)| root(k)));
        }
    } else if n.kind == Kind::ForEach {
        let is_chain = matches!(n.target.get(), Some(Ty::Named(crate::check::TAKEN, _)));
        let items = n.kids.first().filter(|k| k.kind == Kind::Ref && is_chain);
        names.extend(items.and_then(root));
    } else {
        let lent = |k: &&Node| k.kind == Kind::Ref && (k.val == "&mut" || n.kind == Kind::Block);
        names.extend(n.kids.iter().filter(lent).filter_map(root));
    }
    if n.kind == Kind::Lambda {
        if let Some(Ty::Named(changed, _)) = n.target.get() {
            // What a thread takes along is marked in another way, see `once.rs`.
            let changed = changed.split_whitespace();
            let changed = changed.map(|name| name.trim_start_matches('!'));
            names.extend(changed.filter(|name| !name.starts_with(['=', '+'])));
        }
    }
    for k in &n.kids {
        changed_in_place(k, names);
    }
}

/// Whether a variable called `name` gets a new value somewhere below `n`.
fn assigns(n: &Node, name: &str) -> bool {
    let is_name = |path: &str| path.split('.').next() == Some(name);
    let here = match n.kind {
        Kind::Assign => is_name(&n.val),
        Kind::AssignTuple => {
            let places = &n.kids[..n.kids.len() - 1];
            places
                .iter()
                .any(|p| p.kind == Kind::Var && is_name(&p.val))
        }
        _ => false,
    };
    here || n.kids.iter().any(|k| assigns(k, name))
}

/// Whether evaluating the expression can leave the block it is in.
pub(super) fn can_leave(n: &Node) -> bool {
    match n.kind {
        Kind::Try | Kind::Return | Kind::Break | Kind::Continue => true,
        // It leaves itself at most.
        Kind::Lambda => false,
        _ => n.kids.iter().any(can_leave),
    }
}

impl<'a> Lowerer<'a> {
    // ---- variables --------------------------------------------------------

    pub(super) fn find(&self, name: &str) -> Option<usize> {
        let known = self.vars[self.base..].iter();
        known
            .rev()
            .position(|v| v.name == name)
            .map(|i| self.vars.len() - 1 - i)
    }

    /// Whether a variable is better kept in the frame than in locals of its own.
    pub(super) fn wants_memory(&self, name: &str, ty: Ty) -> bool {
        const MAX_LOCALS: usize = 8;
        match ty {
            Ty::Named(..) => {
                self.in_memory.contains(name)
                    || self.layouts.has_map(ty)
                    || self.layouts.width(ty).is_ok_and(|w| w > MAX_LOCALS)
            }
            _ => self.in_memory.contains(name),
        }
    }

    /// Declares a variable that takes over the value.
    pub(super) fn declare(&mut self, name: &'a str, ty: Ty, mut values: Vec<Expr>) -> R<()> {
        if let (Ty::Ref(inner, _), 1) = (ty, values.len()) {
            // Another name for a place.
            let at = self.steady(values.remove(0));
            let place = self.place_of(at, ty)?;
            self.vars.push(Var::plain(name, *inner, place));
            return Ok(());
        }
        let width = self.layouts.width(ty)?;
        if values.len() != width {
            return internal(format!("`{name}` does not fit its value"));
        }
        let place = if self.wants_memory(name, ty) {
            let block = self.local(width, false);
            let mut place = Place::at(Expr::Addr(block, 0));
            if self.is_hot {
                self.hold_calls(&mut values);
                place = self.steady_place(place);
            }
            self.write(place.clone(), values)?;
            place
        } else {
            let locals = self.word_locals(width);
            for (l, v) in locals.iter().zip(values) {
                self.set(*l, v);
            }
            Place::Words(locals.into_iter().map(Expr::Get).collect())
        };
        let owners = self.layouts.owners(ty)?;
        self.vars.push(Var {
            owners,
            ..Var::plain(name, ty, place)
        });
        Ok(())
    }

    /// Makes a variable without a name of a value that is only looked at, so that
    /// it is freed, and returns where it is.
    pub(super) fn keep(&mut self, mut values: Vec<Expr>, ty: Ty) -> R<Place> {
        let written_once = |p: &Place| match p {
            Place::Memory { base, .. } => matches!(base, Expr::Addr(l, _) if self.frozen[*l]),
            Place::Words(_) => false,
        };
        let place = match block_of(&values).filter(written_once) {
            Some(place) if self.is_hot => self.steady_place(place),
            Some(place) => place,
            None => {
                // In locals of its own: the variable the value came from may get another
                // one before this is freed.
                for v in &mut values {
                    self.hold(v);
                }
                Place::Words(values)
            }
        };
        let owners = self.layouts.owners(ty)?;
        self.vars.push(Var {
            owners,
            ..Var::plain("", ty, place.clone())
        });
        Ok(place)
    }

    // ---- owning words -----------------------------------------------------

    fn is_dead(&self, owner: Owner) -> bool {
        self.flow.dead.contains(&owner)
    }

    /// The owning words of variable `var` in `width` words from `at` on.
    fn owners(&self, var: usize, at: usize, width: usize) -> Vec<Owner> {
        self.vars[var]
            .owners
            .iter()
            .filter(|o| (at..at + width).contains(o))
            .map(|o| (var, *o))
            .collect()
    }

    /// Notes that a value was moved out of a variable.
    pub(super) fn moved(&mut self, var: usize, at: usize, width: usize) {
        for o in self.owners(var, at, width) {
            if !self.is_dead(o) {
                self.flow.dead.push(o);
                self.flow.maybe.retain(|m| *m != o);
            }
        }
    }

    /// Notes that part of a variable has a value again. True when there was none
    /// before.
    pub(super) fn renewed(&mut self, var: usize, at: usize, width: usize) -> bool {
        let owners = self.owners(var, at, width);
        let empty = owners.iter().all(|o| self.is_dead(*o));
        self.flow.dead.retain(|d| !owners.contains(d));
        self.flow.maybe.retain(|d| !owners.contains(d));
        empty
    }

    /// Notes that something that was dead is zero from now on.
    fn cleared(&mut self, owner: Owner) {
        self.flow.dead.retain(|d| *d != owner);
        self.flow.maybe.push(owner);
    }

    fn clear(&mut self, (var, word): Owner) -> R<()> {
        let place = self.vars[var].place.part(word, 1);
        self.write(place, vec![Expr::Const(0)])
    }

    // ---- freeing ----------------------------------------------------------

    pub(super) fn free_var(&mut self, var: usize) -> R<()> {
        let v = &self.vars[var];
        if v.owners.is_empty() {
            return Ok(());
        }
        let (ty, place) = (v.ty, v.place.clone());
        if v.is_part {
            if !self.is_dead((var, 0)) {
                let call = self.runtime("__put_length", place.words(2));
                self.out.push(Stmt::Do(call));
            }
            return Ok(());
        }
        if v.is_rest {
            if self.is_dead((var, 0)) {
                return Ok(());
            }
            let args = place.words(2);
            let call = self.glue_call(Glue::DropRest, ty, args);
            self.out.push(Stmt::Do(call));
            return Ok(());
        }
        self.free_part(var, 0, &place, ty)
    }

    /// Frees the part of a variable that starts at word `at`, except for what was
    /// moved out of it.
    pub(super) fn free_part(&mut self, var: usize, at: usize, place: &Place, ty: Ty) -> R<()> {
        let owners = self.owners(var, at, self.layouts.width(ty)?);
        let dead = owners.iter().filter(|o| self.is_dead(**o)).count();
        if dead == owners.len() {
            return Ok(());
        }
        if dead == 0 {
            return self.drop_value(place, ty);
        }
        let shape = self.layouts.shape(ty)?;
        if shape.is_enum && shape.members.len() > 1 {
            // Which of its variants it is shows only when the program runs.
            let tag = self.steady(place.word(0));
            for (i, parts) in shape.members.iter().enumerate() {
                let stmts = self.aside(|s| s.free_parts(var, at, place, parts))?;
                if !stmts.is_empty() {
                    let fits = Expr::bin(Bin::Eq, tag.clone(), Expr::Const(i as i64));
                    self.out.push(Stmt::If(fits, stmts, Vec::new()));
                }
            }
            return Ok(());
        }
        let parts: Vec<Part> = shape.members.iter().flatten().copied().collect();
        self.free_parts(var, at, place, &parts)
    }

    fn free_parts(&mut self, var: usize, at: usize, place: &Place, parts: &[Part]) -> R<()> {
        for part in parts {
            if part.in_cell {
                if !self.is_dead((var, at + part.at)) {
                    self.drop_part(place, part)?;
                }
            } else {
                let inner = self.part(place, part);
                self.free_part(var, at + part.at, &inner, part.ty)?;
            }
        }
        Ok(())
    }

    /// Whether leaving the variables from `mark` on frees anything.
    pub(super) fn frees(&self, mark: usize) -> bool {
        (mark..self.vars.len()).any(|v| self.is_full(v))
    }

    /// Whether a variable still holds something that it has to free.
    pub(super) fn is_full(&self, var: usize) -> bool {
        let owners = &self.vars[var].owners;
        owners.iter().any(|o| !self.is_dead((var, *o)))
    }

    /// Frees what the variables from `mark` on hold, for a jump out of their scope.
    pub(super) fn free_down_to(&mut self, mark: usize) -> R<()> {
        if self.types.has_destructors() {
            for v in self.in_order_of_ends(mark) {
                self.free_var(v)?;
            }
            return Ok(());
        }
        for v in (mark..self.vars.len()).rev() {
            self.free_var(v)?;
        }
        Ok(())
    }

    /// Lends a part of a list, which begins `at` this address and has `kept` in front of it.
    pub(super) fn declare_part(&mut self, at: &Expr, kept: Expr) {
        self.vars.push(Var {
            owners: vec![0],
            is_part: true,
            ..Var::plain("", Ty::I64, Place::Words(vec![at.clone(), kept]))
        });
    }

    /// Ends the loan of the parts of lists among the variables from `mark` on for which
    /// `is_over` says so.
    pub(super) fn end_parts(&mut self, mark: usize, is_over: impl Fn(&Var<'a>) -> bool) -> R<()> {
        for var in (mark..self.vars.len()).rev() {
            let v = &self.vars[var];
            if v.is_part && is_over(v) && !self.flow.stopped {
                self.free_var(var)?;
                self.moved(var, 0, 1);
            }
        }
        Ok(())
    }

    /// The end of the scope of the variables from `mark` on.
    pub(super) fn leave(&mut self, mark: usize) -> R<()> {
        if !self.flow.stopped {
            self.free_down_to(mark)?;
        }
        self.forget(mark);
        Ok(())
    }

    /// The variables from `mark` on are gone.
    pub(super) fn forget(&mut self, mark: usize) {
        self.vars.truncate(mark);
        self.flow.dead.retain(|(v, _)| *v < mark);
        self.flow.maybe.retain(|(v, _)| *v < mark);
    }

    /// The same with values that are still needed afterwards.
    pub(super) fn leave_with(&mut self, mark: usize, values: &mut [Expr]) -> R<()> {
        self.after(values, |s| s.leave(mark))
    }

    // ---- ways that meet ---------------------------------------------------

    /// Lowers one of several ways, all of which start at the current point.
    pub(super) fn way(&mut self, lower: impl FnOnce(&mut Self) -> R<()>) -> R<Way> {
        let flow = self.flow.clone();
        let stmts = self.aside(lower);
        let after = std::mem::replace(&mut self.flow, flow);
        Ok((stmts?, after))
    }

    /// The point where all the ways meet.
    pub(super) fn meet(&mut self, ways: &mut [Way]) -> R<()> {
        let mut open = ways.iter().filter(|(_, f)| !f.stopped);
        let Some((_, first)) = open.next() else {
            self.flow.stopped = true;
            return Ok(());
        };
        let mut dead = first.dead.clone();
        for (_, f) in open {
            dead.retain(|d| f.dead.contains(d));
        }
        let mut maybe: Vec<Owner> = Vec::new();
        for (stmts, f) in ways.iter_mut().filter(|(_, f)| !f.stopped) {
            for d in f.dead.iter().filter(|d| !dead.contains(d)) {
                stmts.extend(self.aside(|s| s.clear(*d))?);
                maybe.push(*d);
            }
            maybe.extend(&f.maybe);
        }
        maybe.sort_unstable();
        maybe.dedup();
        self.flow = Flow {
            dead,
            maybe,
            stopped: false,
        };
        Ok(())
    }

    // ---- loops ------------------------------------------------------------

    /// Starts a loop over the nodes: what they give a new value may be dead now but
    /// not when the second round starts.
    pub(super) fn enter_loop(&mut self, nodes: &[Node], want: Option<Want>) -> R<()> {
        for d in self.flow.dead.clone() {
            let name = self.vars[d.0].name;
            if nodes.iter().any(|n| assigns(n, name)) {
                self.clear(d)?;
                self.cleared(d);
            }
        }
        let label = std::mem::take(&mut self.label);
        self.loops.push(Loop {
            label,
            want,
            vars: self.vars.len(),
            dead: self.flow.dead.clone(),
            maybe: self.flow.maybe.clone(),
            hidden: Hidden::default(),
            broken: false,
        });
        Ok(())
    }

    /// Sets to zero what was moved away since the round started, for the next one.
    pub(super) fn end_round(&mut self) -> R<()> {
        self.end_round_of(self.loops.len())
    }

    /// The same for the loop with this many loops around it, itself among them.
    fn end_round_of(&mut self, depth: usize) -> R<()> {
        let Some(l) = depth.checked_sub(1).and_then(|at| self.loops.get(at)) else {
            return internal("the end of no loop");
        };
        let (vars, dead) = (l.vars, l.dead.clone());
        for d in self.flow.dead.clone() {
            if d.0 < vars && !dead.contains(&d) {
                self.clear(d)?;
                self.cleared(d);
            }
        }
        let maybe = self.flow.maybe.iter().filter(|(v, _)| *v < vars);
        self.loops[depth - 1].maybe.extend(maybe);
        Ok(())
    }

    pub(super) fn leave_loop(&mut self, ends: bool) {
        if let Some(l) = self.loops.pop() {
            self.flow = Flow {
                dead: l.dead,
                maybe: l.maybe,
                stopped: !ends && !l.broken,
            };
        }
    }

    /// `break` or `continue`, for the loop around it or the one with a label.
    pub(super) fn jump(&mut self, s: &'a Node) -> R<()> {
        let at = match s.val.as_str() {
            "" => self.loops.len().checked_sub(1),
            label => self.loops.iter().rposition(|l| l.label == label),
        };
        let Some(at) = at else {
            return internal("a jump outside of a loop");
        };
        let target = self.loops[at].want.as_ref();
        if let (Some(value), Some(want)) = (s.kids.first(), target) {
            let (ty, locals) = (want.ty, want.locals.clone());
            let values = self.value_of(value, ty)?;
            if self.flow.stopped {
                return Ok(());
            }
            let place = Place::Words(locals.into_iter().map(Expr::Get).collect());
            self.write(place, values)?;
        }
        let leaves = s.kind == Kind::Break;
        self.loops[at].broken |= leaves;
        self.free_down_to(self.loops[at].vars)?;
        self.end_round_of(at + 1)?;
        let outwards = self.loops.len() - 1 - at;
        self.out.push(match leaves {
            true => Stmt::Break(outwards),
            false => Stmt::Continue(outwards),
        });
        self.flow.stopped = true;
        Ok(())
    }
}

/// The block of the frame the values are read from, when they are all the words of
/// one, in order.
fn block_of(values: &[Expr]) -> Option<Place> {
    let at = |e: &Expr| match e {
        Expr::Load(at, offset) => match **at {
            Expr::Addr(l, first) => Some((l, first + offset)),
            _ => None,
        },
        _ => None,
    };
    let (block, first) = at(values.first()?)?;
    let consecutive = values
        .iter()
        .enumerate()
        .all(|(i, v)| at(v) == Some((block, first + 8 * i as i32)));
    consecutive.then(|| Place::at(Expr::Addr(block, first)))
}
