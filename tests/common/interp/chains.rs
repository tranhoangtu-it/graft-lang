//! Chains such as `v.map(f).filter(g).first()`. One rule: a value is made when it is asked for,
//! by asking the step before for one, as the iterators of Rust do it. What the functions in the
//! chain do is never looked at, so nothing here can agree by accident with what the compiler
//! takes for a chain that may be worked out at once.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::VecDeque;
use std::rc::Rc;

use graft::ast::Node;

use super::values::Val;
use super::{Arg, Machine, Stop, MAX_PARTS, R};

/// Where values come from. A copy starts where this one is now and goes its own way.
#[derive(Debug)]
pub struct Source(Rc<RefCell<Chain>>);

impl Clone for Source {
    fn clone(&self) -> Source {
        Source::new(self.0.borrow().clone())
    }
}

impl Source {
    fn new(chain: Chain) -> Source {
        Source(Rc::new(RefCell::new(chain)))
    }

    /// The same source, not a copy: what is asked for here is gone there.
    fn same(&self) -> Source {
        Source(self.0.clone())
    }

    /// The values of a collection, or what a chain still has.
    pub(super) fn of(v: Val) -> Source {
        Source::new(match v {
            Val::Chain(chain) => return Source(chain),
            Val::Range(from, step, count) => Chain::Numbers(from, step, Some(count)),
            Val::Variant(name, _, holds) => {
                let held = match &*name {
                    "some" | "ok" => holds.to_vec(),
                    _ => Vec::new(),
                };
                Chain::Through(Source::new(Chain::Items(held.into())))
            }
            list @ Val::List(_) => Chain::Items(list.listed().into()),
            other => Chain::Through(Source::new(Chain::Items(other.listed().into()))),
        })
    }

    pub(super) fn value(self) -> Val {
        Val::Chain(self.0)
    }
}

/// One step of a chain, with the source it asks and what it has to remember. The names and the
/// rules are those of the structs in `std::iter`.
#[derive(Clone, Debug)]
pub enum Chain {
    /// The elements of a list, which Rust can also reach by their positions.
    Items(VecDeque<Val>),
    /// What gives the values of another chain one by one: what `by_ref` gives, or a set.
    Through(Source),
    /// The next number, the step to the one after it, and how many there are if there is an end.
    Numbers(i64, i64, Option<i64>),
    Repeat(Val),
    RepeatWith(Val),
    FromFn(Val),
    Successors(Option<Val>, Val),
    Map(Source, Val),
    Inspect(Source, Val),
    Filter(Source, Val),
    FilterMap(Source, Val),
    /// Without a function the values are collections themselves. The last part says that the
    /// source has ended.
    Flat(Source, Option<Val>, [Option<Source>; 2], bool),
    Take(Source, usize),
    Skip(Source, usize),
    /// The last part says that nothing has been asked for yet.
    StepBy(Source, usize, bool),
    TakeWhile(Source, Val, bool),
    SkipWhile(Source, Val, bool),
    MapWhile(Source, Val),
    Scan(Source, Val, Val),
    Enumerate(Source, usize),
    /// The last part says that it goes by position: it looks how many pairs there are before it
    /// asks for one.
    Zip(Source, Source, bool),
    /// A side that has ended is not asked again.
    Both(Option<Source>, Option<Source>),
    Rev(Source),
    Cycle(Source, Source),
    /// With the value that was looked at, which can be that there is none.
    Peekable(Source, Option<Option<Val>>),
}

/// The functions that take their first argument as a chain, and `zip` and `chain` the second
/// one as well. Whatever else is given a chain gets a list of all its values.
pub(super) fn takes_chain(name: &str, at: usize) -> bool {
    match name {
        "zip" | "chain" => at < 2,
        "iter" | "into_iter" => at == 0,
        _ => at == 0 && (is_step(name) || is_end(name) || is_end_of_chain(name)),
    }
}

fn is_step(name: &str) -> bool {
    matches!(
        name,
        "map"
            | "inspect"
            | "filter"
            | "filter_map"
            | "flat_map"
            | "flatten"
            | "flatten_some"
            | "flatten_ok"
            | "take"
            | "skip"
            | "step_by"
            | "take_while"
            | "skip_while"
            | "map_while"
            | "scan"
            | "enumerate"
            | "zip"
            | "zip_from"
            | "chain"
            | "rev"
            | "cycle"
    )
}

/// What a list answers in the same way.
fn is_end(name: &str) -> bool {
    matches!(
        name,
        "any"
            | "all"
            | "find"
            | "find_map"
            | "position"
            | "rposition"
            | "fold"
            | "try_fold"
            | "try_fold_ok"
            | "reduce"
            | "for_each"
            | "count"
            | "partition"
            | "unzip"
            | "all_ok"
            | "all_some"
            | "sum_ok"
            | "sum_some"
            | "product_ok"
            | "product_some"
    ) || best_of(name).is_some()
}

/// What only a chain is asked for; a list has a rule of its own for it.
fn is_end_of_chain(name: &str) -> bool {
    matches!(
        name,
        "next"
            | "first"
            | "pop_front"
            | "pop_back"
            | "next_back"
            | "last"
            | "get"
            | "nth"
            | "len"
            | "clone"
            | "by_ref"
            | "to_deque"
            | "peekable"
            | "peek"
            | "front"
            | "next_if"
            | "sum"
            | "product"
    ) || name.strip_prefix("pop_").is_some_and(is_end_or_nth)
}

fn is_end_or_nth(name: &str) -> bool {
    is_end(name) || name == "nth"
}

/// How a question for the smallest or the largest value goes: whether it is the largest, whether
/// a function gives a key or compares two, and whether the answer is an `option`.
fn best_of(name: &str) -> Option<(bool, &str, bool)> {
    let is_option = name.starts_with("least") || name.starts_with("greatest");
    let (largest, by) = match name.split_once('_').unwrap_or((name, "")) {
        ("min" | "least", by) => (false, by),
        ("max" | "greatest", by) => (true, by),
        _ => return None,
    };
    matches!(by, "" | "by" | "by_key").then_some((largest, by, is_option))
}

/// What a variant holds that stands for something found, or for no error.
fn held(v: &Val) -> Option<&Val> {
    match v {
        Val::Variant(name, _, holds) if matches!(&**name, "some" | "ok") => holds.first(),
        Val::Variant(..) => None,
        other => panic!("interpreter: expected an `option` or a `result`, found {other:?}"),
    }
}

fn number(i: usize) -> Val {
    Val::Int(i as i64)
}

/// A count that was given, of which a negative one is none.
fn count_of(v: &Val) -> usize {
    v.int().max(0) as usize
}

impl<'a> Machine<'a> {
    /// The answer of the function `f`, with all values if that is a chain.
    pub(super) fn ask(&mut self, f: &Val, args: Vec<Val>) -> R<Val> {
        let answer = self.ask_as_it_is(f, args.into_iter().map(Arg::Val).collect())?;
        self.collected(answer)
    }

    fn ask_as_it_is(&mut self, f: &Val, args: Vec<Arg>) -> R<Val> {
        match f {
            Val::Fn(name) => self.call_function(&name.clone(), args),
            other => panic!("interpreter: {other:?} is no function"),
        }
    }

    /// The value itself, or a list of all values of a chain.
    pub(super) fn collected(&mut self, v: Val) -> R<Val> {
        match v {
            Val::Chain(chain) => {
                let from = Source(chain);
                // `Vec` asks with `next` where it cannot know how many there will be.
                if self.trusted_len(&from).is_some() {
                    self.folded(&from);
                }
                Ok(Val::list(self.all_of(&from)?))
            }
            other => Ok(other),
        }
    }

    fn all_of(&mut self, from: &Source) -> R<Vec<Val>> {
        let mut out = Vec::new();
        while let Some(x) = self.next(from)? {
            out.push(x);
            if out.len() > MAX_PARTS {
                return Err(Stop::Limit);
            }
        }
        Ok(out)
    }

    /// The next value of a chain.
    pub(super) fn next(&mut self, from: &Source) -> R<Option<Val>> {
        self.tick()?;
        let mut chain = from.0.borrow_mut();
        Ok(match &mut *chain {
            Chain::Items(v) => v.pop_front(),
            Chain::Through(of) => self.next(of)?,
            Chain::Numbers(_, _, Some(0)) => None,
            Chain::Numbers(at, step, left) => {
                let x = *at;
                *at = at.wrapping_add(*step);
                *left = left.map(|n| n - 1);
                Some(Val::Int(x))
            }
            Chain::Repeat(x) => Some(x.clone()),
            Chain::RepeatWith(f) => Some(self.ask(f, Vec::new())?),
            Chain::FromFn(f) => held(&self.ask(f, Vec::new())?).cloned(),
            Chain::Successors(now, f) => {
                let Some(x) = now.take() else {
                    return Ok(None);
                };
                *now = held(&self.ask(f, vec![x.clone()])?).cloned();
                Some(x)
            }
            Chain::Map(of, f) => match self.next(of)? {
                Some(x) => Some(self.ask(f, vec![x])?),
                None => None,
            },
            Chain::Inspect(of, f) => {
                let x = self.next(of)?;
                self.inspected(x, f)?
            }
            Chain::Filter(of, f) => loop {
                match self.next(of)? {
                    Some(x) if !self.ask(f, vec![x.clone()])?.truth() => {}
                    x => break x,
                }
            },
            Chain::FilterMap(of, f) => loop {
                let Some(x) = self.next(of)? else {
                    break None;
                };
                if let Some(y) = held(&self.ask(f, vec![x])?) {
                    break Some(y.clone());
                }
            },
            Chain::Flat(of, f, sides, is_over) => self.flat(of, f, sides, is_over, false)?,
            Chain::Take(_, 0) => None,
            Chain::Take(of, left) => {
                *left -= 1;
                self.next(of)?
            }
            Chain::Skip(of, count) => {
                let count = std::mem::take(count);
                self.nth(of, count)?
            }
            Chain::StepBy(of, step, is_first) => {
                let between = if *is_first { 0 } else { *step - 1 };
                *is_first = false;
                self.nth(of, between)?
            }
            Chain::TakeWhile(_, _, true) => None,
            Chain::TakeWhile(of, f, is_over) => match self.next(of)? {
                Some(x) if self.ask(f, vec![x.clone()])?.truth() => Some(x),
                Some(_) => {
                    *is_over = true;
                    None
                }
                None => None,
            },
            Chain::SkipWhile(of, f, has_begun) => loop {
                match self.next(of)? {
                    Some(x) if !*has_begun && self.ask(f, vec![x.clone()])?.truth() => {}
                    Some(x) => {
                        *has_begun = true;
                        break Some(x);
                    }
                    None => break None,
                }
            },
            Chain::MapWhile(of, f) => match self.next(of)? {
                Some(x) => held(&self.ask(f, vec![x])?).cloned(),
                None => None,
            },
            Chain::Scan(of, state, f) => {
                let Some(x) = self.next(of)? else {
                    return Ok(None);
                };
                let mark = self.slots.len();
                let place = self.new_place(state.clone());
                let answer = self.ask_as_it_is(f, vec![Arg::At(place), Arg::Val(x)])?;
                *state = self.slots[mark].clone();
                self.release(mark);
                held(&answer).cloned()
            }
            Chain::Enumerate(of, count) => self.next(of)?.map(|x| {
                *count += 1;
                Val::tuple(vec![number(*count - 1), x])
            }),
            Chain::Zip(a, b, true) if self.size(a).min(self.size(b)) == 0 => None,
            Chain::Zip(a, b, _) => {
                let Some(x) = self.next(a)? else {
                    return Ok(None);
                };
                self.next(b)?.map(|y| Val::tuple(vec![x, y]))
            }
            Chain::Both(a, b) => match self.side(a, false)? {
                Some(x) => Some(x),
                None => match b {
                    Some(b) => self.next(b)?,
                    None => None,
                },
            },
            Chain::Rev(of) => self.next_back(of)?,
            Chain::Cycle(first, now) => match self.next(now)? {
                Some(x) => Some(x),
                None => {
                    *now = first.clone();
                    self.next(now)?
                }
            },
            Chain::Peekable(of, seen) => match seen.take() {
                Some(x) => x,
                None => self.next(of)?,
            },
        })
    }

    /// The last value a chain still has, for those that Rust can go through from the back.
    fn next_back(&mut self, from: &Source) -> R<Option<Val>> {
        self.tick()?;
        let mut chain = from.0.borrow_mut();
        Ok(match &mut *chain {
            Chain::Items(v) => v.pop_back(),
            Chain::Through(of) => self.next_back(of)?,
            Chain::Numbers(_, _, Some(0)) => None,
            Chain::Numbers(at, step, Some(left)) => {
                *left -= 1;
                Some(Val::Int(*at + *step * *left))
            }
            Chain::Map(of, f) => match self.next_back(of)? {
                Some(x) => Some(self.ask(f, vec![x])?),
                None => None,
            },
            Chain::Inspect(of, f) => {
                let x = self.next_back(of)?;
                self.inspected(x, f)?
            }
            Chain::Filter(of, f) => loop {
                match self.next_back(of)? {
                    Some(x) if !self.ask(f, vec![x.clone()])?.truth() => {}
                    x => break x,
                }
            },
            Chain::FilterMap(of, f) => loop {
                let Some(x) = self.next_back(of)? else {
                    break None;
                };
                if let Some(y) = held(&self.ask(f, vec![x])?) {
                    break Some(y.clone());
                }
            },
            Chain::Flat(of, f, sides, is_over) => self.flat(of, f, sides, is_over, true)?,
            Chain::Take(_, 0) => None,
            Chain::Take(of, left) => {
                let beyond = self.size(of).saturating_sub(*left);
                *left -= 1;
                self.nth_back(of, beyond)?
            }
            Chain::Skip(of, count) => match self.size(of) > *count {
                true => self.next_back(of)?,
                false => None,
            },
            Chain::StepBy(of, step, is_first) => {
                let rest = self.size(of) % *step;
                let beyond = match (*is_first, rest) {
                    (true, 0) => *step - 1,
                    (true, rest) => rest - 1,
                    (false, rest) => rest,
                };
                self.nth_back(of, beyond)?
            }
            Chain::Enumerate(of, count) => {
                let x = self.next_back(of)?;
                let at = *count + self.size(of);
                x.map(|x| Val::tuple(vec![number(at), x]))
            }
            Chain::Zip(a, b, true) if self.size(a).min(self.size(b)) == 0 => None,
            Chain::Zip(a, b, _) => {
                // What the longer side has more goes first.
                let (long, short) = (self.size(a), self.size(b));
                for _ in short..long {
                    self.next_back(a)?;
                }
                for _ in long..short {
                    self.next_back(b)?;
                }
                match (self.next_back(a)?, self.next_back(b)?) {
                    (Some(x), Some(y)) => Some(Val::tuple(vec![x, y])),
                    _ => None,
                }
            }
            Chain::Both(a, b) => match self.side(b, true)? {
                Some(x) => Some(x),
                None => match a {
                    Some(a) => self.next_back(a)?,
                    None => None,
                },
            },
            Chain::Rev(of) => self.next(of)?,
            Chain::Peekable(of, seen) => match seen {
                Some(None) => None,
                Some(first) => match self.next_back(of)? {
                    Some(x) => Some(x),
                    None => first.take(),
                },
                None => self.next_back(of)?,
            },
            other => panic!("interpreter: {other:?} from the back"),
        })
    }

    fn inspected(&mut self, x: Option<Val>, f: &Val) -> R<Option<Val>> {
        if let Some(x) = &x {
            self.ask(f, vec![x.clone()])?;
        }
        Ok(x)
    }

    /// One of the two sides of `chain`, which is let go when it has ended.
    fn side(&mut self, side: &mut Option<Source>, back: bool) -> R<Option<Val>> {
        let Some(of) = side else {
            return Ok(None);
        };
        let x = match back {
            true => self.next_back(of)?,
            false => self.next(of)?,
        };
        if x.is_none() {
            *side = None;
        }
        Ok(x)
    }

    /// The next value of `flat_map` and `flatten`, or the last one. The two sides are what is
    /// left of the collections that were begun at the front and at the back.
    fn flat(
        &mut self,
        of: &Source,
        f: &Option<Val>,
        sides: &mut [Option<Source>; 2],
        is_over: &mut bool,
        back: bool,
    ) -> R<Option<Val>> {
        loop {
            if let Some(x) = self.side(&mut sides[usize::from(back)], back)? {
                return Ok(Some(x));
            }
            let found = match (*is_over, back) {
                (true, _) => None,
                (_, true) => self.next_back(of)?,
                (_, false) => self.next(of)?,
            };
            let Some(x) = found else {
                *is_over = true;
                return self.side(&mut sides[usize::from(!back)], back);
            };
            let inside = match f {
                Some(f) => self.ask_as_it_is(f, vec![Arg::Val(x)])?,
                None => x,
            };
            sides[usize::from(back)] = Some(Source::of(inside));
        }
    }

    /// The value after `count` others, which are asked for as well.
    fn nth(&mut self, from: &Source, mut count: usize) -> R<Option<Val>> {
        // These two reach through to their source, which matters where that goes on after `None`.
        match &mut *from.0.borrow_mut() {
            Chain::Skip(of, more) => return self.nth(of, std::mem::take(more) + count),
            Chain::StepBy(of, step, is_first) => {
                if std::mem::take(is_first) {
                    let first = self.next(of)?;
                    if count == 0 {
                        return Ok(first);
                    }
                    count -= 1;
                }
                return self.nth(of, (count + 1) * *step - 1);
            }
            Chain::Rev(of) => return self.nth_back(of, count),
            _ => {}
        }
        for _ in 0..count {
            if self.next(from)?.is_none() {
                return Ok(None);
            }
        }
        self.next(from)
    }

    fn nth_back(&mut self, from: &Source, count: usize) -> R<Option<Val>> {
        // These reach through as well. A `take` or `skip` that has fewer goes to the last value
        // of its source, also to those it does not give.
        match &mut *from.0.borrow_mut() {
            Chain::Rev(of) => return self.nth(of, count),
            Chain::Take(of, left) if *left > count => {
                let beyond = self.size(of).saturating_sub(*left);
                *left -= count + 1;
                return self.nth_back(of, beyond + count);
            }
            Chain::Skip(of, skipped) if self.size(of).saturating_sub(*skipped) > count => {
                return self.nth_back(of, count);
            }
            Chain::Take(of, _) => {
                if let Some(last) = self.size(of).checked_sub(1) {
                    self.nth_back(of, last)?;
                }
                return Ok(None);
            }
            _ => {}
        }
        for _ in 0..count {
            if self.next_back(from)?.is_none() {
                return Ok(None);
            }
        }
        self.next_back(from)
    }

    /// Whether Rust can reach the values by their positions, which `zip` does where both sides
    /// allow it (`TrustedRandomAccess`). Of a range nothing says here whether it was written
    /// with `..=`, for which that does not hold.
    fn is_by_position(&self, from: &Source) -> bool {
        match &*from.0.borrow() {
            Chain::Items(_) | Chain::Numbers(_, 1, Some(_)) => true,
            Chain::Map(of, _) | Chain::Enumerate(of, _) | Chain::Skip(of, _) => {
                self.is_by_position(of)
            }
            Chain::Zip(.., is_by_position) => *is_by_position,
            _ => false,
        }
    }

    /// `a.zip(b)`. Where it goes by position, so does what is in its sides, and a `zip` in there
    /// has no partners to look for any more.
    fn zipped(&self, a: Source, b: Source) -> Chain {
        let is_by_position = self.is_by_position(&a) && self.is_by_position(&b);
        if is_by_position {
            self.shorten(&a, 0);
            self.shorten(&b, 0);
        }
        Chain::Zip(a, b, is_by_position)
    }

    /// Leaves out the last `count` values, for which no function is called.
    fn shorten(&self, from: &Source, count: usize) {
        match &mut *from.0.borrow_mut() {
            Chain::Items(v) => v.truncate(v.len() - count),
            Chain::Numbers(_, _, Some(left)) => *left -= count as i64,
            Chain::Map(of, _) | Chain::Enumerate(of, _) => self.shorten(of, count),
            // Nothing is left of one that skips more than there is.
            Chain::Skip(of, skipped) if self.size(of) <= *skipped => {}
            Chain::Skip(of, _) => self.shorten(of, count),
            Chain::Zip(a, b, _) => {
                let (first, second) = (self.size(a), self.size(b));
                let left = first.min(second) - count;
                self.shorten(a, first - left);
                self.shorten(b, second - left);
            }
            other => panic!("interpreter: {other:?} by position"),
        }
    }

    /// How many values are left where Rust relies on it (`TrustedLen`); `usize::MAX` stands for
    /// no end.
    fn trusted_len(&self, from: &Source) -> Option<usize> {
        let of = |from: &Source| self.trusted_len(from);
        let side = |side: &Option<Source>| side.as_ref().map_or(Some(0), of);
        Some(match &*from.0.borrow() {
            Chain::Items(v) => v.len(),
            Chain::Numbers(_, _, left) => left.map_or(usize::MAX, |n| n as usize),
            Chain::Repeat(_) | Chain::RepeatWith(_) => usize::MAX,
            Chain::Through(a) | Chain::Map(a, _) | Chain::Enumerate(a, _) | Chain::Rev(a) => of(a)?,
            Chain::Take(a, count) => of(a)?.min(*count),
            Chain::Skip(a, _) | Chain::StepBy(a, ..) if self.is_by_position(a) => {
                self.known_size(from)?
            }
            Chain::Zip(a, b, _) => of(a)?.min(of(b)?),
            Chain::Both(a, b) => side(a)?.saturating_add(side(b)?),
            Chain::Peekable(_, Some(None)) => 0,
            Chain::Peekable(a, seen) => of(a)?.saturating_add(usize::from(seen.is_some())),
            _ => return None,
        })
    }

    /// Prepares a chain for a question that goes to its end by `fold`. There `zip` looks how
    /// many pairs there are and asks for no value after them, and so does `take` by position.
    fn folded(&self, from: &Source) {
        let mut chain = from.0.borrow_mut();
        let ends_at = match &*chain {
            Chain::Map(of, _)
            | Chain::Inspect(of, _)
            | Chain::Filter(of, _)
            | Chain::FilterMap(of, _)
            | Chain::Flat(of, ..)
            | Chain::Enumerate(of, _)
            | Chain::SkipWhile(of, ..)
            | Chain::Peekable(of, _) => return self.folded(of),
            Chain::Skip(of, count) if self.trusted_len(of).is_some_and(|n| *count <= n) => {
                return self.folded(of);
            }
            Chain::Both(a, b) => {
                return [a, b]
                    .into_iter()
                    .flatten()
                    .for_each(|side| self.folded(side));
            }
            Chain::Take(of, count) if self.is_by_position(of) => self.size(of).min(*count),
            Chain::Zip(a, b, _) => match (self.trusted_len(a), self.trusted_len(b)) {
                (Some(a), Some(b)) => a.min(b),
                _ => return,
            },
            _ => return,
        };
        let whole = std::mem::replace(&mut *chain, Chain::Items(VecDeque::new()));
        *chain = Chain::Take(Source::new(whole), ends_at);
    }

    /// The same for `count`, of which `take` has one of its own that asks for the values.
    fn folded_to_count(&self, from: &Source) {
        match &*from.0.borrow() {
            Chain::Take(..) => return,
            Chain::Enumerate(of, _) | Chain::Peekable(of, _) => return self.folded_to_count(of),
            Chain::Skip(of, count) if self.trusted_len(of).is_some_and(|n| *count <= n) => {
                return self.folded_to_count(of);
            }
            Chain::Both(a, b) => {
                let sides = [a, b].into_iter().flatten();
                return sides.for_each(|side| self.folded_to_count(side));
            }
            _ => {}
        }
        self.folded(from);
    }

    /// How many values are left. Rust knows it for these without asking for one, and for no other.
    fn known_size(&self, from: &Source) -> Option<usize> {
        let of = |from: &Source| self.known_size(from);
        Some(match &*from.0.borrow() {
            Chain::Items(v) => v.len(),
            Chain::Numbers(_, _, left) => (*left)? as usize,
            Chain::Through(a)
            | Chain::Map(a, _)
            | Chain::Inspect(a, _)
            | Chain::Enumerate(a, _)
            | Chain::Rev(a) => of(a)?,
            Chain::Take(a, count) => of(a)?.min(*count),
            Chain::Skip(a, count) => of(a)?.saturating_sub(*count),
            Chain::StepBy(a, step, true) => of(a)?.div_ceil(*step),
            Chain::StepBy(a, step, false) => of(a)? / *step,
            Chain::Zip(a, b, _) => of(a)?.min(of(b)?),
            Chain::Peekable(_, Some(None)) => 0,
            Chain::Peekable(a, seen) => of(a)? + usize::from(seen.is_some()),
            _ => return None,
        })
    }

    fn size(&self, from: &Source) -> usize {
        self.known_size(from)
            .unwrap_or_else(|| panic!("interpreter: nobody knows the length of {from:?}"))
    }

    /// The functions that chains are made of: a step gives a new chain, and what ends one asks
    /// for as many values as it needs. `None` when `name` is none of these.
    pub(super) fn one_by_one(
        &mut self,
        module: &str,
        name: &str,
        a: &[Val],
        n: &'a Node,
    ) -> R<Option<Val>> {
        if let ("iter", Some(chain)) = (module, made_by(name, a)) {
            return Ok(Some(Source::new(chain).value()));
        }
        let is_collection = matches!(
            a.first(),
            Some(Val::List(_) | Val::Range(..) | Val::Set(_) | Val::Map(_) | Val::Chain(_))
        );
        let is_chain = matches!(a.first(), Some(Val::Chain(_)));
        // A deque and a heap have functions of the same names.
        if !is_collection || !is_chain && matches!(module, "set" | "deque" | "heap" | "map") {
            return Ok(None);
        }
        let rest = &a[1..];
        if let (Val::Range(from, step, count), "rev" | "step_by") = (&a[0], name) {
            return self.range_step(name, (*from, *step, *count), rest, n);
        }
        let from = || Source::of(a[0].clone());
        if matches!(name, "iter" | "into_iter") {
            return Ok(Some(from().value()));
        }
        if is_step(name) {
            return Ok(Some(Source::new(self.step(name, from(), rest, n)?).value()));
        }
        if is_end(name) {
            return self.end(name, &from(), rest, n).map(Some);
        }
        let begins = self.keeps_chains && matches!(name, "to_deque" | "peekable");
        let of_range = matches!(a[0], Val::Range(..)) && matches!(name, "first" | "last" | "get");
        if begins || of_range || is_chain && is_end_of_chain(name) {
            return self.question(name, &from(), rest, n).map(Some);
        }
        Ok(None)
    }

    /// `rev` and `step_by` of a range give a range.
    fn range_step(
        &mut self,
        name: &str,
        (from, step, count): (i64, i64, i64),
        rest: &[Val],
        n: &'a Node,
    ) -> R<Option<Val>> {
        if name == "rev" {
            let last = from + (count - 1) * step;
            return Ok(Some(Val::Range(last, -step, count)));
        }
        let by = self.step_size(&rest[0], n)? as i64;
        let count = (count + by - 1) / by;
        Ok(Some(Val::Range(from, step * by, count)))
    }

    fn step_size(&self, by: &Val, n: &Node) -> R<usize> {
        match by.int() {
            by if by < 1 => self.trap(&format!("a step is at least 1, found {by}"), n),
            by => Ok(by as usize),
        }
    }

    fn step(&mut self, name: &str, of: Source, rest: &[Val], n: &'a Node) -> R<Chain> {
        let f = || rest[0].clone();
        Ok(match name {
            "map" => Chain::Map(of, f()),
            "inspect" => Chain::Inspect(of, f()),
            "filter" => Chain::Filter(of, f()),
            "filter_map" => Chain::FilterMap(of, f()),
            "flat_map" => Chain::Flat(of, Some(f()), [None, None], false),
            "flatten" | "flatten_some" | "flatten_ok" => Chain::Flat(of, None, [None, None], false),
            "take" => Chain::Take(of, count_of(&rest[0])),
            "skip" => Chain::Skip(of, count_of(&rest[0])),
            "step_by" => Chain::StepBy(of, self.step_size(&rest[0], n)?, true),
            "take_while" => Chain::TakeWhile(of, f(), false),
            "skip_while" => Chain::SkipWhile(of, f(), false),
            "map_while" => Chain::MapWhile(of, f()),
            "scan" => Chain::Scan(of, f(), rest[1].clone()),
            "enumerate" => Chain::Enumerate(of, 0),
            "zip" => self.zipped(of, Source::of(rest[0].clone())),
            "zip_from" => {
                let numbers = Chain::Numbers(rest[0].int(), 1, None);
                self.zipped(of, Source::new(numbers))
            }
            "chain" => Chain::Both(Some(of), Some(Source::of(rest[0].clone()))),
            "rev" => Chain::Rev(of),
            "cycle" => Chain::Cycle(of.clone(), of),
            _ => panic!("interpreter: no step `{name}` of a chain"),
        })
    }

    /// What ends a chain and has a function of its own, or stops at the first error.
    fn end(&mut self, name: &str, from: &Source, rest: &[Val], n: &'a Node) -> R<Val> {
        if let Some((largest, by, is_option)) = best_of(name) {
            let best = self.best(largest, by, from, rest)?;
            return match best {
                _ if is_option => Ok(Val::option(best)),
                Some(x) => Ok(x),
                None => self.trap(&format!("an empty list has no `{name}`"), n),
            };
        }
        if matches!(
            name,
            "for_each" | "fold" | "partition" | "unzip" | "sum" | "product"
        ) {
            self.folded(from);
        }
        if name == "count" {
            self.folded_to_count(from);
        }
        Ok(match name {
            "sum" | "product" => {
                let all = self.all_of(from)?;
                super::lists::total(name, &all, n)
            }
            "any" | "all" | "find" | "position" => {
                let mut found = None;
                let mut at = 0;
                while let Some(x) = self.next(from)? {
                    if self.ask(&rest[0], vec![x.clone()])?.truth() != (name == "all") {
                        found = Some((at, x));
                        break;
                    }
                    at += 1;
                }
                match name {
                    "any" => Val::Bool(found.is_some()),
                    "all" => Val::Bool(found.is_none()),
                    "find" => Val::option(found.map(|(_, x)| x)),
                    _ => Val::option(found.map(|(at, _)| number(at))),
                }
            }
            "rposition" => {
                let mut at = self.size(from);
                loop {
                    let Some(x) = self.next_back(from)? else {
                        break Val::option(None);
                    };
                    at -= 1;
                    if self.ask(&rest[0], vec![x])?.truth() {
                        break Val::option(Some(number(at)));
                    }
                }
            }
            "find_map" => loop {
                let Some(x) = self.next(from)? else {
                    break Val::option(None);
                };
                let answer = self.ask(&rest[0], vec![x])?;
                if held(&answer).is_some() {
                    break answer;
                }
            },
            "for_each" => {
                while let Some(x) = self.next(from)? {
                    self.ask(&rest[0], vec![x])?;
                }
                Val::Unit
            }
            "fold" => {
                let mut out = rest[0].clone();
                while let Some(x) = self.next(from)? {
                    out = self.ask(&rest[1], vec![out, x])?;
                }
                out
            }
            "reduce" => {
                let mut out = self.next(from)?;
                self.folded(from);
                while let Some(so_far) = out.take() {
                    match self.next(from)? {
                        Some(x) => out = Some(self.ask(&rest[0], vec![so_far, x])?),
                        None => return Ok(Val::option(Some(so_far))),
                    }
                }
                Val::option(None)
            }
            "try_fold" | "try_fold_ok" => {
                let mut out = rest[0].clone();
                while let Some(x) = self.next(from)? {
                    let answer = self.ask(&rest[1], vec![out, x])?;
                    match held(&answer) {
                        Some(so_far) => out = so_far.clone(),
                        None => return Ok(answer),
                    }
                }
                match name {
                    "try_fold" => Val::option(Some(out)),
                    _ => Val::variant("ok", 0, vec![out]),
                }
            }
            "count" => {
                let mut count = 0;
                while let Some(x) = self.next(from)? {
                    count += match rest {
                        [f] => usize::from(self.ask(f, vec![x])?.truth()),
                        _ => 1,
                    };
                }
                number(count)
            }
            "partition" => {
                let (mut yes, mut no) = (Vec::new(), Vec::new());
                while let Some(x) = self.next(from)? {
                    match self.ask(&rest[0], vec![x.clone()])?.truth() {
                        true => yes.push(x),
                        false => no.push(x),
                    }
                }
                Val::tuple(vec![Val::list(yes), Val::list(no)])
            }
            "unzip" => {
                let pairs = self.all_of(from)?;
                let (a, b) = pairs.iter().map(Val::pair).unzip();
                Val::tuple(vec![Val::list(a), Val::list(b)])
            }
            _ => self.up_to_an_error(name, from, n)?,
        })
    }

    /// `collect`, `sum` and `product` into an `option` or a `result`, which ask for nothing
    /// more after the first `none` or error.
    fn up_to_an_error(&mut self, name: &str, from: &Source, n: &'a Node) -> R<Val> {
        let mut good = Vec::new();
        while let Some(x) = self.next(from)? {
            match held(&x) {
                Some(x) => good.push(x.clone()),
                None => return Ok(x),
            }
        }
        let all = match name.split_once('_') {
            Some((what @ ("sum" | "product"), _)) => super::lists::total(what, &good, n),
            _ => Val::list(good),
        };
        Ok(match name.ends_with("ok") {
            true => Val::variant("ok", 0, vec![all]),
            false => Val::option(Some(all)),
        })
    }

    /// The smallest or the largest value: of several that are equal the first smallest and the
    /// last largest one.
    fn best(&mut self, largest: bool, by: &str, from: &Source, rest: &[Val]) -> R<Option<Val>> {
        let mut best: Option<(Val, Val)> = None;
        while let Some(x) = self.next(from)? {
            let key = match by {
                "by_key" => self.ask(&rest[0], vec![x.clone()])?,
                _ => x.clone(),
            };
            let better = match &best {
                None => true,
                Some((so_far, _)) => {
                    let order = match by {
                        "by" => match self.ask(&rest[0], vec![so_far.clone(), x.clone()])? {
                            Val::Variant(_, 0, _) => Some(Ordering::Less),
                            Val::Variant(_, 1, _) => Some(Ordering::Equal),
                            Val::Variant(_, 2, _) => Some(Ordering::Greater),
                            other => panic!("interpreter: {other:?} is no order"),
                        },
                        _ => so_far.order(&key),
                    };
                    match (largest, by) {
                        (false, _) => order == Some(Ordering::Greater),
                        // A number that is none is not less than another one.
                        (true, "by_key") => order != Some(Ordering::Greater),
                        (true, _) => matches!(order, Some(Ordering::Less | Ordering::Equal)),
                    }
                }
            };
            if best.is_none() {
                self.folded(from);
            }
            if better {
                best = Some((key, x));
            }
        }
        Ok(best.map(|(_, x)| x))
    }

    /// What a chain answers that a list knows by itself, and what one in a variable is asked.
    fn question(&mut self, name: &str, from: &Source, rest: &[Val], n: &'a Node) -> R<Val> {
        Ok(match name {
            "next" | "first" | "pop_front" => Val::option(self.next(from)?),
            "next_back" | "pop_back" => Val::option(self.next_back(from)?),
            "last" => {
                self.folded(from);
                Val::option(self.all_of(from)?.pop())
            }
            "get" | "nth" | "pop_nth" => {
                let x = match usize::try_from(rest[0].int()) {
                    Ok(at) => self.nth(from, at)?,
                    Err(_) => None,
                };
                Val::option(x)
            }
            // `count` goes by this name too, and it asks for every value.
            "len" => match self.known_size(from).filter(|_| n.val != ".count") {
                Some(size) => number(size),
                None => {
                    self.folded_to_count(from);
                    number(self.all_of(from)?.len())
                }
            },
            "clone" => from.clone().value(),
            "by_ref" => Source::new(Chain::Through(from.same())).value(),
            // A chain in a variable goes on being one; without that both give a deque.
            "to_deque" | "peekable" => match self.keeps_chains {
                true => Source::new(Chain::Peekable(from.same(), None)).value(),
                false => Val::list(self.all_of(from)?),
            },
            "peek" | "front" => {
                let x = self.next(from)?;
                self.put_back(from, x.clone());
                Val::option(x)
            }
            "next_if" => {
                let x = self.next(from)?;
                let fits = match &x {
                    Some(x) => self.ask(&rest[0], vec![x.clone()])?.truth(),
                    None => false,
                };
                if !fits {
                    self.put_back(from, x);
                    return Ok(Val::option(None));
                }
                Val::option(x)
            }
            _ => {
                let name = name.strip_prefix("pop_").unwrap_or(name);
                self.end(name, from, rest, n)?
            }
        })
    }

    /// Makes `x` what the chain gives next, which is also that there is nothing more.
    fn put_back(&mut self, from: &Source, x: Option<Val>) {
        match &mut *from.0.borrow_mut() {
            Chain::Peekable(_, seen) => *seen = Some(x),
            other => panic!("interpreter: a look at the next value of {other:?}"),
        }
    }
}

/// What makes values without a collection.
fn made_by(name: &str, a: &[Val]) -> Option<Chain> {
    Some(match (name, a) {
        ("from_fn", [f]) => Chain::FromFn(f.clone()),
        ("repeat", [x]) => Chain::Repeat(x.clone()),
        ("repeat_with", [f]) => Chain::RepeatWith(f.clone()),
        ("successors", [first, f]) => Chain::Successors(held(first).cloned(), f.clone()),
        _ => return None,
    })
}

/// `from..`, the numbers without an end.
pub(super) fn numbers_from(from: i64) -> Val {
    Source::new(Chain::Numbers(from, 1, None)).value()
}
