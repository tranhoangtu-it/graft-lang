//! Where a loop that is running can go on in later code of its function, for programs that
//! get other code while they run (`hot.rs`).
//!
//! At the end of every round there is a door. When the function has got other code since, and
//! that has a door with the same key, the loop hands its variables over and goes on there; what
//! the later code returns is what the function returns. The key says all that both sides have to
//! agree about: the names and types of the variables around the loop, down to the fields of the
//! types, which of them are names for the same thing, and which have nothing in them.
//!
//! All that goes through a door are words. A variable that is kept in the frame has a local with
//! its address for that, so it stays where it is: the frame it is in is there until the later
//! code returns.

use super::values::Place;
use super::Lowerer;
use crate::ir::{Door, Expr, Func, Local, Stmt};
use crate::layout::makeup;
use crate::types::Ty;

/// What a loop needs besides the variables of the program.
#[derive(Default)]
pub(super) struct Hidden {
    /// How the loop goes on, with what is the same for all rounds.
    pub(super) kind: String,
    pub(super) words: Vec<Expr>,
    pub(super) types: Vec<Ty>,
    /// It goes through values that are made one by one: how far that is stands in no variable
    /// the later code could take over.
    pub(super) stays: bool,
}

/// Collects the words of a door, and the text that has to be the same on both sides.
#[derive(Default)]
struct Keys {
    key: String,
    words: Vec<Local>,
}

impl Keys {
    /// False for a word that is not there any more when the round is over.
    fn word(&mut self, e: &Expr) -> bool {
        match e {
            Expr::Get(l) => {
                let known = self.words.iter().position(|w| w == l);
                let at = known.unwrap_or_else(|| {
                    self.words.push(*l);
                    self.words.len() - 1
                });
                self.key.push_str(&format!(" {at}"));
                true
            }
            // The later code has one of its own.
            Expr::Const(_)
            | Expr::Text(_)
            | Expr::Data(_)
            | Expr::Table(_)
            | Expr::FnValue(_)
            | Expr::InnerValue(_) => {
                self.key.push_str(" =");
                true
            }
            _ => false,
        }
    }

    fn place(&mut self, place: &Place) -> bool {
        match place {
            Place::Words(words) => words.iter().all(|w| self.word(w)),
            Place::Memory { base, offset } => {
                self.key.push_str(&format!(" at{offset}"));
                self.word(base)
            }
        }
    }
}

impl Lowerer<'_> {
    /// The door of the innermost loop, if it can have one.
    pub(super) fn door(&mut self) -> Option<Stmt> {
        if !self.is_hot || !self.outer.is_empty() {
            return None;
        }
        let vars = self.loops.last()?.vars;
        let mut keys = Keys::default();
        let mut types = vec![self.ret];
        for l in &self.loops {
            if l.hidden.stays {
                return None;
            }
            keys.key
                .push_str(&format!("[{} {}", l.hidden.kind, l.label));
            types.extend(&l.hidden.types);
            if !l.hidden.words.iter().all(|w| keys.word(w)) {
                return None;
            }
            let given = l.want.iter().flat_map(|w| &w.locals);
            keys.key.push_str(&format!(" {}]", given.count()));
        }
        let round = self.loops.last()?;
        for (at, v) in self.vars[..vars].iter().enumerate() {
            if v.is_unset || v.lazy.is_some() {
                return None;
            }
            keys.key.push_str(&format!(";{}:{}", v.name, v.ty.name()));
            types.push(v.ty);
            if !keys.place(&v.place) {
                return None;
            }
            for o in &v.owners {
                let state = match (at, *o) {
                    own if round.dead.contains(&own) => '-',
                    own if round.maybe.contains(&own) => '?',
                    _ => '+',
                };
                keys.key.push(state);
            }
            if v.is_rest {
                keys.key.push('r');
            }
            if v.is_part {
                keys.key.push('p');
            }
        }
        if let Some(at) = self.ret_at {
            keys.word(&Expr::Get(at));
        }
        keys.key.push('|');
        keys.key.push_str(&makeup(types, self.types));
        let record = self.local(keys.words.len().max(1), false);
        self.doors.push(Door {
            key: keys.key,
            words: keys.words,
            record,
        });
        Some(Stmt::Door(self.doors.len() - 1))
    }
}

/// Whether everything the function reads after it was entered through a door went through it
/// or was made since. If not, something that was still to be used stayed behind. What nothing
/// before the loop writes is not missed: some words of a value are never set, such as what
/// would be in a `none`.
pub(super) fn is_complete(f: &Func, door: usize) -> bool {
    let mut has = vec![true; f.locals.len()];
    written_before(&f.body, door, &mut has);
    for l in &f.doors[door].words {
        has[*l] = true;
    }
    let mut run = Run {
        has,
        loops: Vec::new(),
        made: vec![None; f.locals.len()],
        is_block: f.locals.iter().map(|words| *words > 0).collect(),
        is_fine: true,
    };
    run.find_first(&f.body);
    run.enter(&f.body, door) && run.is_fine
}

/// Takes note of all locals that are written before the loop with the door. True if that is
/// in here.
fn written_before(stmts: &[Stmt], door: usize, has: &mut [bool]) -> bool {
    stmts.iter().any(|s| {
        let mut blocks = |e: &Expr| e.locals(&mut |l| has[l] = false);
        match s {
            Stmt::Set(l, e) => {
                blocks(e);
                has[*l] = false;
            }
            Stmt::Store { at, value, .. }
            | Stmt::Poke { at, value, .. }
            | Stmt::StoreByte { at, value } => {
                blocks(at);
                blocks(value);
            }
            Stmt::Fill { local, .. } => has[*local] = false,
            Stmt::Do(e) => blocks(e),
            Stmt::If(cond, yes, no) => {
                blocks(cond);
                return written_before(yes, door, has) || written_before(no, door, has);
            }
            Stmt::Loop { cond, body, next } => {
                if next.last() == Some(&Stmt::Door(door)) {
                    return true;
                }
                blocks(cond);
                return written_before(body, door, has) || written_before(next, door, has);
            }
            _ => {}
        }
        false
    })
}

/// Follows a function from a door on.
struct Run {
    /// The locals that hold something.
    has: Vec<bool>,
    /// What all jumps out of each loop around have in common.
    loops: Vec<Option<Vec<bool>>>,
    /// The statement each block of the frame appears in first: there it is made, by a store or
    /// by a call that gets its address for the result.
    made: Vec<Option<*const Stmt>>,
    is_block: Vec<bool>,
    is_fine: bool,
}

impl Run {
    fn find_first(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            let mut note = |l: Local| {
                self.made[l].get_or_insert(s as *const Stmt);
            };
            match s {
                Stmt::Set(l, e) => {
                    note(*l);
                    e.locals(&mut note);
                }
                Stmt::Store { at, value, .. }
                | Stmt::Poke { at, value, .. }
                | Stmt::StoreByte { at, value } => {
                    at.locals(&mut note);
                    value.locals(&mut note);
                }
                Stmt::Fill { local, value, .. } => {
                    note(*local);
                    value.locals(&mut note);
                }
                Stmt::Do(e) | Stmt::Return(Some(e)) => e.locals(&mut note),
                Stmt::If(cond, yes, no) => {
                    cond.locals(&mut note);
                    self.find_first(yes);
                    self.find_first(no);
                }
                Stmt::Loop { cond, body, next } => {
                    cond.locals(&mut note);
                    self.find_first(body);
                    self.find_first(next);
                }
                Stmt::Break(_) | Stmt::Continue(_) | Stmt::Return(None) | Stmt::Door(_) => {}
            }
        }
    }

    /// Goes to the loop with the door and on from there. False if it is not in here.
    fn enter(&mut self, stmts: &[Stmt], door: usize) -> bool {
        for (i, s) in stmts.iter().enumerate() {
            let found = match s {
                Stmt::Loop { next, .. } if next.last() == Some(&Stmt::Door(door)) => {
                    self.stmt(s);
                    true
                }
                Stmt::Loop { body, next, .. } => {
                    let given = self.has.clone();
                    self.loops.push(None);
                    let found = self.enter(body, door);
                    let left = self.loops.pop().flatten();
                    if found {
                        // The rest of this round is over, and others may follow.
                        self.has = given;
                        self.block(next);
                        self.rounds(s, left);
                    }
                    found
                }
                Stmt::If(_, yes, no) => self.enter(yes, door) || self.enter(no, door),
                _ => false,
            };
            if found {
                self.block(&stmts[i + 1..]);
                return true;
            }
        }
        false
    }

    fn block(&mut self, stmts: &[Stmt]) {
        stmts.iter().for_each(|s| self.stmt(s));
    }

    /// The statement `s` works out `e`.
    fn reads(&mut self, e: &Expr, s: &Stmt) {
        e.locals(&mut |l| {
            if self.is_block[l] && self.made[l] == Some(s as *const Stmt) {
                self.has[l] = true;
            }
            self.is_fine &= self.has[l];
        });
    }

    /// After a jump nothing that follows is run, so nothing is missing there.
    fn stop(&mut self) {
        self.has.fill(true);
    }

    fn meet(&mut self, other: &[bool]) {
        for (a, b) in self.has.iter_mut().zip(other) {
            *a &= b;
        }
    }

    /// The loop `s` from the start of a round on. `left` is what the jumps out of it that were
    /// seen before have in common.
    fn rounds(&mut self, s: &Stmt, left: Option<Vec<bool>>) {
        let Stmt::Loop { cond, body, next } = s else {
            return;
        };
        self.reads(cond, s);
        let given = self.has.clone();
        self.loops.push(left);
        self.block(body);
        // A `continue` can come from anywhere in the body.
        self.has.clone_from(&given);
        self.block(next);
        let left = self.loops.pop().flatten();
        self.has = given;
        if matches!(cond, Expr::Const(c) if *c != 0) {
            self.stop();
        }
        if let Some(left) = left {
            self.meet(&left);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Set(l, e) => {
                self.reads(e, s);
                self.has[*l] = true;
            }
            Stmt::Store { at, value, .. }
            | Stmt::Poke { at, value, .. }
            | Stmt::StoreByte { at, value } => {
                self.reads(value, s);
                match at {
                    Expr::Addr(block, _) => self.has[*block] = true,
                    _ => self.reads(at, s),
                }
            }
            Stmt::Fill { local, value, .. } => {
                self.reads(value, s);
                self.has[*local] = true;
            }
            Stmt::Do(e) => self.reads(e, s),
            Stmt::Return(value) => {
                if let Some(e) = value {
                    self.reads(e, s);
                }
                self.stop();
            }
            Stmt::If(cond, yes, no) => {
                self.reads(cond, s);
                let given = self.has.clone();
                self.block(yes);
                let after = std::mem::replace(&mut self.has, given);
                self.block(no);
                self.meet(&after);
            }
            Stmt::Loop { .. } => self.rounds(s, None),
            Stmt::Break(outwards) => {
                let at = self.loops.len().checked_sub(outwards + 1);
                if let Some(left) = at.and_then(|at| self.loops.get_mut(at)) {
                    match left {
                        Some(left) => {
                            for (a, b) in left.iter_mut().zip(&self.has) {
                                *a &= b;
                            }
                        }
                        None => *left = Some(self.has.clone()),
                    }
                }
                self.stop();
            }
            Stmt::Continue(_) => self.stop(),
            // It hands on what there is, also what has nothing in it.
            Stmt::Door(_) => {}
        }
    }
}
