//! Chains of functions that take values one by one: `numbers.map(f).filter(g).take(3)`. Such
//! a chain is no value while the program runs. What each of its functions has to remember
//! lies in locals, and the loop that goes through the values has the code of all of them in
//! it, from the last one, which asks for a value, to the first, which has it.

use std::rc::Rc;

use super::exprs::{is_place, Spot};
use super::flow::Var;
use super::nested::Nested;
use super::values::Place;
use super::{add, internal, Lowerer, R};
use crate::ast::{Kind, Node};
use crate::check::{self, chained, given_by, gone_through};
use crate::instance::Instance;
use crate::ir::{Bin, Callee, Expr, Local, Stmt};
use crate::names;
use crate::types::Ty;

/// A function in a local that takes a value over, or only looks at it if it is `lent`.
#[derive(Clone, Copy)]
pub(super) struct Function {
    at: Local,
    lent: bool,
}

/// Where the next value of a chain comes from.
pub(super) enum Lazy {
    /// A function called with an address, which gives an `option`.
    Next {
        symbol: String,
        at: Expr,
    },
    /// The elements of a list from one address to another. They are looked at where they are,
    /// or copied, if the list `stays`.
    List {
        at: Local,
        end: Expr,
        step: i64,
        stays: bool,
        /// How many there were at the start.
        len: Expr,
    },
    /// Where the elements of a list are, which stay there.
    Places {
        at: Local,
        end: Expr,
        step: i64,
        len: Expr,
    },
    Numbers {
        x: Local,
        step: Expr,
        left: Option<Local>,
    },
    /// The same values over and over again: `at` starts at `first` again behind the last.
    Cycle {
        list: Expr,
        at: Local,
        end: Expr,
        step: i64,
    },
    /// What a function gives, which is an `option` if there can be an end.
    Made {
        f: Local,
        may_end: bool,
    },
    Repeat {
        place: Place,
    },
    /// The values of a whole chain over and over again: when there is none left, what the chain
    /// remembers gets back what it `starts` with, but only once for a value.
    Again {
        of: Rc<Lazy>,
        starts: Vec<(Local, Local)>,
        ends: Local,
    },
    Successors {
        state: Place,
        f: Local,
    },
    Map {
        of: Rc<Lazy>,
        from: Ty,
        f: Function,
    },
    /// Only values that a function says `keep` about; the first of the others is the `last`.
    Filter {
        of: Rc<Lazy>,
        f: Local,
        ends: bool,
    },
    /// `filter_map` and `map_while`, whose function gives an `option`.
    FilterMap {
        of: Rc<Lazy>,
        from: Ty,
        f: Function,
        ends: bool,
    },
    Take {
        of: Rc<Lazy>,
        left: Local,
    },
    Skip {
        of: Rc<Lazy>,
        left: Local,
    },
    SkipWhile {
        of: Rc<Lazy>,
        f: Local,
        is_over: Local,
    },
    StepBy {
        of: Rc<Lazy>,
        n: Expr,
        has_begun: Local,
    },
    Enumerate {
        of: Rc<Lazy>,
        i: Local,
        step: i64,
    },
    /// What is in the options or the results, whose type is `from`, that have something good.
    Present {
        of: Rc<Lazy>,
        from: Ty,
    },
    Inspect {
        of: Rc<Lazy>,
        f: Local,
    },
    Zip {
        a: Rc<Lazy>,
        b: Rc<Lazy>,
        first: Ty,
    },
    /// The pairs of a `zip`, when as many values as are `left` were taken out of its second side.
    After {
        of: Rc<Lazy>,
        other: Rc<Lazy>,
        second: Ty,
        left: Local,
    },
    Chain {
        a: Rc<Lazy>,
        b: Rc<Lazy>,
        is_second: Local,
    },
    Scan {
        of: Rc<Lazy>,
        from: Ty,
        state: Expr,
        f: Local,
    },
    /// One that has its next value ready if somebody looked at it: `state` is 0 if nobody
    /// did, 1 if there is one at `value` and 2 if there is none.
    Peekable {
        of: Rc<Lazy>,
        state: Local,
        value: Place,
    },
    /// The values of the chains that a function gives.
    Nested(Nested),
    /// The elements of the list that `f` makes of each value, or of the value itself.
    Flat {
        of: Rc<Lazy>,
        from: Ty,
        f: Option<Function>,
        list: Local,
        at: Local,
        step: i64,
    },
}

/// A value of a chain, and whether it has to be freed: it belongs to a list that stays, or owns
/// nothing, unless it `is_own`.
pub(super) struct Given {
    pub(super) place: Place,
    is_own: bool,
}

impl Lazy {
    /// What a chain remembers from one value to the next. `check::can_repeat` knows for which
    /// chains that is all.
    fn remembers(&self, found: &mut Vec<Local>) {
        match self {
            Lazy::List { at, .. } | Lazy::Places { at, .. } => found.push(*at),
            Lazy::Numbers { x, left, .. } => {
                found.push(*x);
                found.extend(*left);
            }
            Lazy::Map { of, .. }
            | Lazy::Filter { of, .. }
            | Lazy::FilterMap { of, .. }
            | Lazy::Inspect { of, .. }
            | Lazy::Present { of, .. } => of.remembers(found),
            Lazy::Take { of, left: own }
            | Lazy::Skip { of, left: own }
            | Lazy::SkipWhile {
                of, is_over: own, ..
            }
            | Lazy::StepBy {
                of, has_begun: own, ..
            }
            | Lazy::Enumerate { of, i: own, .. } => {
                found.push(*own);
                of.remembers(found);
            }
            Lazy::Zip { a, b, .. } => {
                a.remembers(found);
                b.remembers(found);
            }
            Lazy::Chain { a, b, is_second } => {
                found.push(*is_second);
                a.remembers(found);
                b.remembers(found);
            }
            _ => {}
        }
    }
}

/// What happens when there is no value left.
#[derive(Clone)]
pub(super) struct End {
    first: Vec<Stmt>,
    /// Goes on with the next round of a loop instead of leaving it.
    goes_on: bool,
    /// How many loops are around the point, besides the one that is meant.
    depth: usize,
}

impl End {
    /// Leaves the loop around the point.
    fn leave() -> End {
        End {
            first: Vec::new(),
            goes_on: false,
            depth: 0,
        }
    }

    /// Goes on with the next round of the loop around the point.
    pub(super) fn next_round(first: Vec<Stmt>) -> End {
        End {
            first,
            goes_on: true,
            depth: 0,
        }
    }

    /// The same inside of one more loop.
    pub(super) fn deeper(&self) -> End {
        End {
            depth: self.depth + 1,
            ..self.clone()
        }
    }

    fn stmts(&self) -> Vec<Stmt> {
        let mut all = self.first.clone();
        all.push(match self.goes_on {
            true => Stmt::Continue(self.depth),
            false => Stmt::Break(self.depth),
        });
        all
    }
}

/// The value whose words are in these locals.
fn in_locals(value: &[Local]) -> Place {
    Place::Words(value.iter().map(|l| Expr::Get(*l)).collect())
}

pub(super) fn is_zero(e: Expr) -> Expr {
    Expr::bin(Bin::Eq, e, Expr::Const(0))
}

/// The node that a call of a function which says nothing is about: `x.iter()`, `x.by_ref()`.
pub(super) fn through(n: &Node) -> &Node {
    match (n.kind, n.target.get()) {
        (Kind::Call, Some(Ty::Named(check::SAME | "std::iter::by_ref", _))) => through(&n.kids[0]),
        _ => n,
    }
}

/// The functions that make a list of another one, value by value.
const OF_VALUES: [&str; 19] = [
    "map",
    "filter",
    "filter_map",
    "flat_map",
    "flatten",
    "flatten_some",
    "flatten_ok",
    "take",
    "skip",
    "take_while",
    "skip_while",
    "map_while",
    "step_by",
    "enumerate",
    "zip",
    "zip_from",
    "chain",
    "rev",
    "peekable",
];

/// Those whose loop is written here. Of the others the library has the loop, see `put_in`.
const ENDS: [&str; 13] = [
    "find", "find_map", "position", "any", "all", "first", "get", "fold", "for_each", "all_ok",
    "all_some", "rfind", "nth_back",
];

/// The name of a function of the library that makes a list of another one, value by value. One
/// that gives the places of elements which there is no copy of goes by the same name, see
/// `places_in`.
pub(super) fn of_list(full: &'static str) -> Option<&'static str> {
    let name = full
        .strip_prefix("std::vec::")
        .or(full.strip_prefix("std::range::"));
    name.map(check::without_seen)
        .filter(|f| OF_VALUES.contains(f))
}

impl<'a> Lowerer<'a> {
    /// Whether values with a function `drop` come one by one through a chain. What stands for
    /// the types of a function is known here, and not to the checker.
    pub(super) fn ends_one_by_one(&self, n: &Node) -> bool {
        check::ends_one_by_one(n, self.types, &|n: &Node| self.ty(n).ok())
    }

    /// A call of a function for lists as the end of a chain, if somebody can tell in which
    /// order the functions of the chain are called, or how often: they come value by value
    /// then, as in Rust, and no list is made on the way.
    pub(super) fn in_order(&mut self, n: &'a Node) -> R<Option<Vec<Expr>>> {
        let told = match self.sigs.runtime {
            true => None,
            false => check::in_turn(n, self.sigs),
        };
        let told = told.or_else(|| check::in_chain(n).filter(|_| self.ends_one_by_one(n)));
        let Some(function) = told else {
            return Ok(None);
        };
        // Nobody can tell from which end a list is made that is turned round then.
        if function == "rev" && !check::is_loud(&n.kids[0], self.sigs) {
            return Ok(None);
        }
        self.with_zips(n, false, |s| {
            if OF_VALUES.contains(&function) {
                return s.all_in_list(n);
            }
            match ENDS.contains(&function) {
                true => s.chain_ends(n, function),
                false => s.put_in(n, function),
            }
        })
        .map(Some)
    }

    /// Notes which calls of `zip` in the chain look how long their sides are, while `lower`
    /// runs.
    pub(super) fn with_zips<X>(
        &mut self,
        n: &'a Node,
        in_loop: bool,
        lower: impl FnOnce(&mut Self) -> R<X>,
    ) -> R<X> {
        let counting = match self.sigs.runtime {
            true => Vec::new(),
            false => check::counting(n, in_loop, self.sigs),
        };
        let around = std::mem::replace(&mut self.counting, counting);
        let made = lower(self);
        self.counting = around;
        made
    }

    /// Whether what the functions of a chain of calls for lists do shows between the rounds of
    /// a loop.
    pub(super) fn is_acting(&self, n: &Node) -> bool {
        !self.sigs.runtime && check::shows(n, self.sigs) || self.ends_one_by_one(n)
    }

    /// Whether the function that is the argument `at` of a call only looks at the last value
    /// that it gets.
    fn only_looks(&self, n: &Node, at: usize) -> bool {
        let sig = self
            .target(n)
            .and_then(|(name, _)| self.sigs.function(name));
        let param = sig.and_then(|s| s.params.get(at).copied());
        matches!(param, Some(Ty::Fn([.., Ty::Ref(..)], _)))
    }

    /// Whether the values of the expression come one by one.
    pub(super) fn is_chain(&self, n: &Node) -> R<bool> {
        let ty = self.ty(n)?.target();
        Ok(chained(ty).is_some() || given_by(self.types, ty).is_some())
    }

    /// The type of the values that something of this type gives.
    pub(super) fn values_of(&self, ty: Ty) -> R<Ty> {
        let ty = ty.target();
        let known = chained(ty).or_else(|| given_by(self.types, ty));
        let known = known.or_else(|| ty.element()).or_else(|| ty.items());
        known.map_or_else(|| internal(format!("no values in `{}`", ty.name())), Ok)
    }

    /// The function that an argument is, in a local.
    fn function_in(&mut self, n: &'a Node) -> R<Local> {
        let value = self.word(n)?;
        let f = self.word_local();
        self.set(f, value);
        Ok(f)
    }

    pub(super) fn number_in(&mut self, n: &'a Node) -> R<Local> {
        let value = self.word(n)?;
        let l = self.word_local();
        self.set(l, value);
        Ok(l)
    }

    /// The same for how many values are taken or left out.
    fn count_in(&mut self, n: &'a Node) -> R<Local> {
        let value = self.word(n)?;
        let value = self.limit(n, value)?;
        let l = self.word_local();
        self.set(l, value);
        Ok(l)
    }

    pub(super) fn zero(&mut self) -> Local {
        let l = self.word_local();
        self.set(l, Expr::Const(0));
        l
    }

    // ---- where values come from -------------------------------------------

    /// Gets a chain ready: everything that stands in it is evaluated, in order, but no value
    /// is asked for yet.
    pub(super) fn open(&mut self, n: &'a Node) -> R<Rc<Lazy>> {
        self.open_from(n, false)
    }

    /// The same for something that goes on where it is if `is_there` says so.
    fn open_from(&mut self, n: &'a Node, is_there: bool) -> R<Rc<Lazy>> {
        let is_there =
            is_there || matches!(n.target.get(), Some(Ty::Named("std::iter::by_ref", _)));
        let mut n = through(n);
        // `for x in &mut list.iter().map(f)`
        if n.kind == Kind::Ref
            && matches!(self.target(&n.kids[0]), Some((f, _)) if of_list(f).is_some())
        {
            n = &n.kids[0];
        }
        if n.kind == Kind::Var {
            if let Some(lazy) = self.find(&n.val).and_then(|v| self.vars[v].lazy.clone()) {
                return Ok(lazy);
            }
        }
        if n.kind == Kind::Range && n.val == "a.." {
            let x = self.number_in(&n.kids[0])?;
            return Ok(Rc::new(Lazy::Numbers {
                x,
                step: Expr::Const(1),
                left: None,
            }));
        }
        if let (Kind::Call, Some((name, types))) = (n.kind, self.target(n)) {
            let gives_chain = chained(self.ty(n)?).is_some();
            if let Some(function) = name.strip_prefix("std::iter::").filter(|_| gives_chain) {
                return self.stage(n, function, types).map(Rc::new);
            }
            if gives_chain {
                return self.open_function(n, name, types);
            }
            // One of a range stays one if that is what comes out.
            let is_range = self.ty(n)?.target().is_range();
            match of_list(name).filter(|_| !is_range) {
                Some("rev") if name.ends_with("_seen") => {
                    return self.places_in(&n.kids[0], true).map(Rc::new);
                }
                Some("rev") => return self.open_back(&n.kids[0]),
                None => {}
                // The next value can be looked at in what is kept only.
                Some("peekable") => return self.open(&n.kids[0]),
                Some(function) => return self.stage(n, function, types).map(Rc::new),
            }
        }
        self.source(n, is_there || n.kind == Kind::Ref && n.val == "&mut")
            .map(Rc::new)
    }

    /// Something that is no chain itself. `is_there` says that it goes on where it is.
    fn source(&mut self, n: &'a Node, is_there: bool) -> R<Lazy> {
        let ty = self.ty(n)?.target();
        if let Ty::Named(name, types) = ty {
            if given_by(self.types, ty).is_some() {
                let node = if n.kind == Kind::Ref { &n.kids[0] } else { n };
                let stays = matches!(node.target.get(), Some(Ty::Named(check::IN_PLACE, _)));
                // One that was made for this call is nowhere yet.
                let is_made = !is_place(node) && !matches!(self.ty(node)?, Ty::Ref(..));
                let place = match (is_there || stays) && !is_made {
                    true => self.spot(n)?.place.address()?,
                    false => {
                        let values = self.value_of(n, ty)?;
                        self.in_chain(values, ty)?
                    }
                };
                let at = self.steady(place);
                let next = crate::types::intern(&format!("{name}::next"));
                let symbol = self.symbol_of(next, types);
                return Ok(Lazy::Next { symbol, at });
            }
            if name == "deque" && is_there {
                let place = self.spot(n)?.place.address()?;
                let at = self.steady(place);
                let symbol = self.need(Instance::Fn("std::deque::pop_front", types));
                return Ok(Lazy::Next { symbol, at });
            }
        }
        if ty.is_range() {
            let spot = self.spot(n)?;
            let words = self.steady_place(spot.place).words(3);
            let [x, left] = [self.word_local(), self.word_local()];
            self.set(x, words[0].clone());
            self.set(left, words[2].clone());
            let mut step = words[1].clone();
            if !matches!(step, Expr::Const(_)) {
                self.hold(&mut step);
            }
            return Ok(Lazy::Numbers {
                x,
                step,
                left: Some(left),
            });
        }
        let elem = self.values_of(ty)?;
        let step = 8 * self.layouts.stride(elem)? as i64;
        let spot = self.spot(n)?;
        // `numbers.zip(&words)` only looks at the words.
        let is_made = matches!(ty, Ty::Vec(_)) && n.kind != Kind::Ref && !is_place(n);
        let owner = spot.owner.filter(|_| is_made);
        let (list, stays) = match owner {
            Some(_) => {
                let mut list = self.take(spot)?.remove(0);
                self.hold(&mut list);
                (list, false)
            }
            None => {
                let list = self.as_list(spot)?;
                (self.steady(list), true)
            }
        };
        let at = self.word_local();
        let end = self.end_of(&list, step);
        self.set(at, add(list.clone(), 8));
        let len = list.clone().load(0);
        if !stays {
            // What nobody asks for is freed with the list.
            self.vars.push(Var {
                owners: vec![0],
                is_rest: true,
                ..Var::plain("", ty, Place::Words(vec![list, Expr::Get(at)]))
            });
        }
        Ok(Lazy::List {
            at,
            end,
            step,
            stays,
            len,
        })
    }

    /// The places of the elements of a list that is only looked at, from the last one on if it
    /// `is_back`.
    pub(super) fn places_in(&mut self, n: &'a Node, is_back: bool) -> R<Lazy> {
        let elem = self.values_of(self.ty(n)?)?;
        let step = 8 * self.layouts.stride(elem)? as i64;
        let spot = self.spot(n)?;
        let list = self.steady(spot.place.word(0));
        let at = self.word_local();
        let mut len = list.clone().load(0);
        self.hold(&mut len);
        let behind = self.end_of(&list, step);
        let first = add(list, 8);
        let (from, end, step) = match is_back {
            true => (add(behind, -step), add(first, -step), -step),
            false => (first, behind, step),
        };
        self.set(at, from);
        Ok(Lazy::Places { at, end, step, len })
    }

    /// The address behind the last element of a list.
    fn end_of(&mut self, list: &Expr, step: i64) -> Expr {
        let bytes = Expr::bin(Bin::Mul, list.clone().load(0), Expr::Const(step));
        let mut end = Expr::bin(Bin::Add, add(list.clone(), 8), bytes);
        self.hold(&mut end);
        end
    }

    /// Puts a value into a block of the frame that belongs to nobody else, and gives the
    /// address.
    pub(super) fn in_block(&mut self, values: Vec<Expr>, ty: Ty) -> R<Expr> {
        let block = self.local(values.len().max(1), false);
        let place = Place::at(Expr::Addr(block, 0));
        self.write(place.clone(), values)?;
        let owners = self.layouts.owners(ty)?;
        self.vars.push(Var {
            owners,
            ..Var::plain("", ty, place.clone())
        });
        place.address()
    }

    /// One of the functions of `iter` that give a chain.
    fn stage(&mut self, n: &'a Node, function: &str, types: &'static [Ty]) -> R<Lazy> {
        // The places of the elements of a list that is only looked at.
        let is_seen = matches!(self.target(n), Some((full, _)) if full.ends_with("_seen"));
        let of = match function {
            _ if is_seen => Rc::new(self.places_in(&n.kids[0], false)?),
            "from_fn" | "repeat_with" => {
                let f = self.function_in(&n.kids[0])?;
                let may_end = function == "from_fn";
                return Ok(Lazy::Made { f, may_end });
            }
            "of_list" => {
                let ty = Ty::Vec(types[0].leak());
                let list = self.value_of(&n.kids[0], ty)?;
                return self.source_of(list, ty);
            }
            "repeat" => {
                let mut values = self.value_of(&n.kids[0], types[0])?;
                self.hold_all(&mut values);
                let place = self.kept(values, types[0])?.place;
                let place = self.steady_place(place);
                return Ok(Lazy::Repeat { place });
            }
            "successors" => {
                let ty = self.ty(&n.kids[0])?;
                let first = self.value_of(&n.kids[0], ty)?;
                let state = Place::at(self.in_chain(first, ty)?);
                let f = self.function_in(&n.kids[1])?;
                return Ok(Lazy::Successors { state, f });
            }
            "cycle" if !self.sigs.runtime && check::is_loud(&n.kids[0], self.sigs) => {
                let of = self.open(&n.kids[0])?;
                let mut state = Vec::new();
                of.remembers(&mut state);
                let mut starts = Vec::new();
                for l in state {
                    let start = self.word_local();
                    self.set(start, Expr::Get(l));
                    starts.push((l, start));
                }
                let ends = self.word_local();
                return Ok(Lazy::Again { of, starts, ends });
            }
            "cycle" => {
                let elem = types[0];
                let step = 8 * self.layouts.stride(elem)? as i64;
                let list = match self.is_chain(&n.kids[0])? {
                    true => self.collected(&n.kids[0])?,
                    false => {
                        let spot = self.spot(&n.kids[0])?;
                        self.as_list(spot)?
                    }
                };
                let list = self.steady(list);
                let end = self.end_of(&list, step);
                let at = self.word_local();
                self.set(at, add(list.clone(), 8));
                return Ok(Lazy::Cycle {
                    list,
                    at,
                    end,
                    step,
                });
            }
            _ => self.open(&n.kids[0])?,
        };
        self.stage_after(n, function, types, of)
    }

    /// The same after the chain that it goes on with.
    pub(super) fn stage_after(
        &mut self,
        n: &'a Node,
        function: &str,
        types: &'static [Ty],
        of: Rc<Lazy>,
    ) -> R<Lazy> {
        let lent = self.only_looks(n, 1);
        let from = match self.values_of(self.ty(&n.kids[0])?) {
            Ok(ty) => ty,
            Err(_) => types.first().copied().unwrap_or(Ty::Unit),
        };
        let arg = n.kids.get(1);
        let arg = || arg.map_or_else(|| internal(format!("`{function}` of nothing")), Ok);
        Ok(match function {
            "map" => Lazy::Map {
                of,
                from,
                f: Function {
                    at: self.function_in(arg()?)?,
                    lent,
                },
            },
            "filter" | "take_while" => Lazy::Filter {
                of,
                f: self.function_in(arg()?)?,
                ends: function == "take_while",
            },
            "filter_map" | "map_while" => Lazy::FilterMap {
                of,
                from,
                f: Function {
                    at: self.function_in(arg()?)?,
                    lent,
                },
                ends: function == "map_while",
            },
            "take" => Lazy::Take {
                of,
                left: self.count_in(arg()?)?,
            },
            "skip" => Lazy::Skip {
                of,
                left: self.count_in(arg()?)?,
            },
            "skip_while" => {
                let f = self.function_in(arg()?)?;
                let is_over = self.zero();
                Lazy::SkipWhile { of, f, is_over }
            }
            "step_by" => {
                let step = self.word(arg()?)?;
                let mut step = self.limit(arg()?, step)?;
                self.hold(&mut step);
                let mut words = vec![Expr::Text("step_by".to_string()), step.clone()];
                words.extend(self.blame(n));
                let check = self.runtime("__step", words);
                self.out.push(Stmt::Do(check));
                let has_begun = self.zero();
                Lazy::StepBy {
                    of,
                    n: step,
                    has_begun,
                }
            }
            "enumerate" => Lazy::Enumerate {
                of,
                i: self.zero(),
                step: 1,
            },
            "flatten_some" | "flatten_ok" => Lazy::Present { of, from },
            "inspect" => Lazy::Inspect {
                of,
                f: self.function_in(arg()?)?,
            },
            "peekable" => {
                let whole = Ty::with_args("option", &[from]);
                let none = vec![Expr::Const(0); self.layouts.width(whole)?];
                let value = Place::at(self.in_chain(none, whole)?);
                let state = self.zero();
                Lazy::Peekable { of, state, value }
            }
            "zip" => {
                let b = self.open(arg()?)?;
                // Rust looks how long the sides are where it can, and calls nothing for a value
                // that has no partner.
                let left = match self.counting.contains(&(std::ptr::from_ref(n) as usize)) {
                    true => {
                        let left = self.word_local();
                        let size = self.known_size(&of)?;
                        self.set(left, size);
                        let other = Lazy::Take {
                            of: b.clone(),
                            left,
                        };
                        let size = self.known_size(&other)?;
                        self.set(left, size);
                        Some(left)
                    }
                    false => None,
                };
                let zip = Lazy::Zip {
                    a: of,
                    b,
                    first: from,
                };
                match left {
                    Some(left) => Lazy::Take {
                        of: Rc::new(zip),
                        left,
                    },
                    None => zip,
                }
            }
            "zip_from" => {
                let numbers = Lazy::Numbers {
                    x: self.number_in(arg()?)?,
                    step: Expr::Const(1),
                    left: None,
                };
                Lazy::Zip {
                    a: of,
                    b: Rc::new(numbers),
                    first: from,
                }
            }
            "chain" => {
                let b = self.open(arg()?)?;
                let is_second = self.zero();
                Lazy::Chain {
                    a: of,
                    b,
                    is_second,
                }
            }
            "scan" => {
                let start = self.value_of(arg()?, types[1])?;
                let state = self.in_chain(start, types[1])?;
                let f = self.function_in(&n.kids[2])?;
                Lazy::Scan { of, from, state, f }
            }
            "flat_map" if check::nested(arg()?, self.sigs).is_some() => {
                let f = arg()?;
                let Some(tail) = check::nested(f, self.sigs) else {
                    return internal("a function that gives no chain");
                };
                Lazy::Nested(self.open_nested(of, (f, tail), from, lent)?)
            }
            "flat_map" | "flatten" => {
                let f = match function {
                    "flat_map" => Some(Function {
                        at: self.function_in(arg()?)?,
                        lent,
                    }),
                    _ => None,
                };
                let elem = types[types.len() - 1];
                let step = 8 * self.layouts.stride(elem)? as i64;
                let [list, at] = [self.word_local(), self.word_local()];
                self.set(list, Expr::Text(String::new()));
                self.set(at, add(Expr::Get(list), 8));
                self.vars.push(Var {
                    owners: vec![0],
                    is_rest: true,
                    ..Var::plain(
                        "",
                        Ty::Vec(elem.leak()),
                        Place::Words(vec![Expr::Get(list), Expr::Get(at)]),
                    )
                });
                let from = match f {
                    Some(_) => from,
                    None => Ty::Vec(elem.leak()),
                };
                Lazy::Flat {
                    of,
                    from,
                    f,
                    list,
                    at,
                    step,
                }
            }
            _ => return internal(format!("no chain with `{function}`")),
        })
    }

    /// A call of a function that ends in a chain: what is in it is done here.
    fn open_function(
        &mut self,
        n: &'a Node,
        name: &'static str,
        types: &'static [Ty],
    ) -> R<Rc<Lazy>> {
        let sigs = self.sigs;
        let (Some(f), Some(sig)) = (sigs.generator(name)?, sigs.function(name)) else {
            return internal(format!("no function `{name}` to put in here"));
        };
        let mut given = Vec::new();
        for (a, param) in n.kids.iter().zip(&sig.params) {
            let ty = self.types.filled(*param, &sig.generics, types);
            let mut words = match ty {
                Ty::Ref(t, false) => vec![self.lend(a, *t)?],
                Ty::Ref(_, true) => vec![self.spot(a)?.place.address()?],
                Ty::Slice(..) => {
                    let spot = self.spot(a)?;
                    vec![self.as_list(spot)?]
                }
                _ => self.value_of(a, ty)?,
            };
            for w in &mut words {
                self.hold(w);
            }
            given.push((ty, words));
        }
        let line = self.line(n);
        let own = self.vars.len();
        let base = std::mem::replace(&mut self.base, own);
        let generics = std::mem::replace(&mut self.generics, sig.generics.clone());
        let args = std::mem::replace(&mut self.args, types);
        let at_line = self.at_line.replace(line);
        super::flow::changed_in_place(&f.kids[3], &mut self.in_memory);
        let opened = self.open_body(f, given);
        // Its variables stay, since the chain uses them, but nothing finds them by name.
        for v in &mut self.vars[own..] {
            v.name = "";
        }
        self.base = base;
        self.generics = generics;
        self.args = args;
        self.at_line = at_line;
        opened
    }

    /// Runs the body of a function up to the chain it ends in. `given` are the types and the
    /// words of its parameters.
    fn open_body(&mut self, f: &'a Node, given: Vec<(Ty, Vec<Expr>)>) -> R<Rc<Lazy>> {
        for (p, (ty, mut words)) in f.kids[0].kids.iter().zip(given) {
            match ty {
                Ty::Ref(..) => {
                    let place = self.place_of(words.remove(0), ty)?;
                    self.vars.push(Var::plain(&p.val, ty.target(), place));
                }
                Ty::Slice(..) => {
                    self.vars.push(Var::plain(&p.val, ty, Place::Words(words)));
                }
                _ => self.declare(&p.val, ty, words)?,
            }
        }
        let Some((last, before)) = f.kids[3].kids.split_last() else {
            return internal("an empty function");
        };
        for s in before {
            self.stmt(s)?;
        }
        self.open(&last.kids[0])
    }
    // ---- one value ----------------------------------------------------------

    /// The words that a function in a local makes of some words.
    fn made_by(&mut self, f: Local, words: Vec<Expr>, ret: Ty) -> R<Vec<Expr>> {
        self.result_of(Callee::Local(f), words, ret)
    }

    /// What a function makes of a value, which is gone then unless it stays in its list.
    fn made_of(&mut self, f: Function, value: Given, from: Ty, ret: Ty) -> R<Vec<Expr>> {
        let Given { place, is_own } = value;
        if !f.lent {
            let words = self.read(place, from)?;
            return self.made_by(f.at, words, ret);
        }
        let word = self.borrowed(place.clone(), from)?;
        let mut made = self.made_by(f.at, vec![word], ret)?;
        if is_own {
            self.after(&mut made, |s| s.drop_value(&place, from))?;
        }
        Ok(made)
    }

    /// Whether a function that only looks at a value says yes.
    fn says(&mut self, f: Local, place: &Place, ty: Ty) -> R<Expr> {
        let word = self.borrowed(place.clone(), ty)?;
        let mut said = self.made_by(f, vec![word], Ty::Bool)?.remove(0);
        self.hold(&mut said);
        Ok(said)
    }

    pub(super) fn put(&mut self, out: &[Local], words: Vec<Expr>) {
        for (l, w) in out.iter().zip(words) {
            self.set(*l, w);
        }
    }

    /// Frees a value that nobody asked for.
    fn drop_words(&mut self, value: &[Local], ty: Ty) -> R<()> {
        self.drop_value(&in_locals(value), ty)
    }

    /// The words of a value for somebody who takes it over: a copy of what stays in its list.
    fn taken_over(&mut self, value: &Given, ty: Ty) -> R<Vec<Expr>> {
        match value.is_own {
            true => self.read(value.place.clone(), ty),
            false => self.clone_of(ty, value.place.clone()),
        }
    }

    /// The statements that free a value, if it has to be.
    fn unasked(&mut self, value: &Given, ty: Ty) -> R<Vec<Stmt>> {
        match value.is_own {
            true => self.aside(|s| s.drop_value(&value.place, ty)),
            false => Ok(Vec::new()),
        }
    }

    /// The value in an `option`, or the end if there is none.
    fn unpacked(&mut self, mut words: Vec<Expr>, ty: Ty, out: &[Local], end: &End) -> R<()> {
        self.hold_all(&mut words);
        self.out
            .push(Stmt::If(is_zero(words[0].clone()), end.stmts(), Vec::new()));
        let at = self.payload(ty)?;
        self.put(out, words[at..at + out.len()].to_vec());
        Ok(())
    }

    /// Where the value of a `some` starts.
    pub(super) fn payload(&mut self, ty: Ty) -> R<usize> {
        let shape = self.layouts.shape(Ty::with_args("option", &[ty]))?;
        Ok(shape.members[1].first().map_or(1, |p| p.at))
    }

    /// Repeats what `each` writes until it leaves the loop.
    pub(super) fn again(&mut self, each: impl FnOnce(&mut Self) -> R<()>) -> R<()> {
        let body = self.aside(each)?;
        self.out.push(Stmt::Loop {
            cond: Expr::Const(1),
            body,
            next: Vec::new(),
        });
        Ok(())
    }

    /// Whether nobody has to free the values of a chain: they own nothing, or are still in a
    /// list that stays.
    pub(super) fn lends(&self, lazy: &Lazy, ty: Ty) -> bool {
        let [first, second] = match ty.tuple_parts() {
            Some([a, b]) => [*a, *b],
            _ => [ty, ty],
        };
        !self.layouts.is_owned(ty)
            || match lazy {
                Lazy::List { stays, .. } => *stays,
                Lazy::Cycle { .. } | Lazy::Repeat { .. } => true,
                Lazy::Filter { of, .. }
                | Lazy::Take { of, .. }
                | Lazy::Skip { of, .. }
                | Lazy::SkipWhile { of, .. }
                | Lazy::StepBy { of, .. }
                | Lazy::Inspect { of, .. } => self.lends(of, ty),
                Lazy::Enumerate { of, .. } => self.lends(of, second),
                Lazy::Zip { a, b, .. } => self.lends(a, first) && self.lends(b, second),
                Lazy::Chain { a, b, .. } => self.lends(a, ty) && self.lends(b, ty),
                _ => false,
            }
    }

    pub(super) fn locals_of(&mut self, ty: Ty) -> R<Vec<Local>> {
        let width = self.layouts.width(ty)?;
        Ok(self.word_locals(width))
    }

    /// The next value, for somebody who only looks at it if `looks` says so: it need not be
    /// copied out of a list that stays then.
    pub(super) fn next_of(&mut self, lazy: &Lazy, ty: Ty, looks: bool, end: &End) -> R<Given> {
        if looks && self.lends(lazy, ty) {
            let place = self.look(lazy, ty, end)?;
            let is_own = false;
            return Ok(Given { place, is_own });
        }
        let out = self.locals_of(ty)?;
        self.pull(lazy, ty, &out, end)?;
        Ok(Given {
            place: in_locals(&out),
            is_own: true,
        })
    }

    /// The element that `at` has come to, and goes on to the one after it.
    fn element_after(&mut self, at: Local, step: i64, ty: Ty) -> R<Place> {
        let place = match self.layouts.width(ty)? {
            1 => {
                let mut word = Expr::Get(at).load(0);
                self.hold(&mut word);
                Place::Words(vec![word])
            }
            _ => {
                let mut now = Expr::Get(at);
                self.hold(&mut now);
                Place::at(now)
            }
        };
        self.set(at, add(Expr::Get(at), step));
        Ok(place)
    }

    /// Where the next value of a chain that `lends` its values is, or what is to be done at the
    /// end.
    fn look(&mut self, lazy: &Lazy, ty: Ty, end: &End) -> R<Place> {
        match lazy {
            Lazy::List {
                at,
                end: last,
                step,
                ..
            } => {
                let is_over = Expr::bin(Bin::Eq, Expr::Get(*at), last.clone());
                self.out.push(Stmt::If(is_over, end.stmts(), Vec::new()));
                self.element_after(*at, *step, ty)
            }
            Lazy::Cycle {
                list,
                at,
                end: last,
                step,
            } => {
                self.around(list, *at, last, end);
                self.element_after(*at, *step, ty)
            }
            Lazy::Repeat { place } => Ok(place.clone()),
            Lazy::Filter { of, f, ends: true } => {
                let place = self.look(of, ty, end)?;
                let fits = self.says(*f, &place, ty)?;
                self.out.push(Stmt::If(fits, Vec::new(), end.stmts()));
                Ok(place)
            }
            Lazy::Filter { of, f, .. } => self.until(|s| {
                let place = s.look(of, ty, &end.deeper())?;
                let fits = s.says(*f, &place, ty)?;
                s.out.push(Stmt::If(fits, vec![Stmt::Break(0)], Vec::new()));
                Ok(place)
            }),
            Lazy::Take { of, left } => {
                self.one_less(*left, end);
                self.look(of, ty, end)
            }
            Lazy::Skip { of, left } => {
                match self.jumps(of, ty) {
                    true => self.go_behind(of, *left),
                    false => self.again(|s| {
                        s.one_less(*left, &End::leave());
                        s.look(of, ty, &end.deeper())?;
                        Ok(())
                    })?,
                }
                self.look(of, ty, end)
            }
            Lazy::SkipWhile { of, f, is_over } => self.until(|s| {
                let place = s.look(of, ty, &end.deeper())?;
                s.leaves_if(Expr::Get(*is_over));
                let skips = s.says(*f, &place, ty)?;
                let no = vec![Stmt::Set(*is_over, Expr::Const(1)), Stmt::Break(0)];
                s.out.push(Stmt::If(skips, Vec::new(), no));
                Ok(place)
            }),
            Lazy::StepBy { of, n, has_begun } => {
                let skip = self.step_over(of, n, *has_begun);
                self.look(&skip, ty, end)
            }
            Lazy::Inspect { of, f } => {
                let place = self.look(of, ty, end)?;
                let word = self.borrowed(place.clone(), ty)?;
                self.made_by(*f, vec![word], Ty::Unit)?;
                Ok(place)
            }
            Lazy::Enumerate { of, i, step } => {
                let [_, inner] = ty.tuple_parts().unwrap_or(&[]) else {
                    return internal("no pair");
                };
                let place = self.look(of, *inner, end)?;
                let mut words = vec![Expr::Get(*i)];
                self.hold(&mut words[0]);
                self.set(*i, add(Expr::Get(*i), *step));
                words.extend(self.read(place, *inner)?);
                Ok(Place::Words(words))
            }
            Lazy::Zip { a, b, first } => {
                let [_, second] = ty.tuple_parts().unwrap_or(&[]) else {
                    return internal("no pair");
                };
                let left = self.look(a, *first, end)?;
                let right = self.look(b, *second, end)?;
                let mut words = self.read(left, *first)?;
                words.extend(self.read(right, *second)?);
                Ok(Place::Words(words))
            }
            // Its value can be in one of two lists.
            Lazy::Chain { a, b, is_second } => {
                let out = self.locals_of(ty)?;
                self.one_of(*is_second, end, |s, is_first, end| {
                    let place = s.look(if is_first { a } else { b }, ty, end)?;
                    let words = s.read(place, ty)?;
                    s.put(&out, words);
                    Ok(())
                })?;
                Ok(in_locals(&out))
            }
            _ => {
                let out = self.locals_of(ty)?;
                self.pull(lazy, ty, &out, end)?;
                Ok(in_locals(&out))
            }
        }
    }

    /// The same for what `each` finds in a loop, which it leaves when there is something.
    fn until(&mut self, each: impl FnOnce(&mut Self) -> R<Place>) -> R<Place> {
        let mut found = None;
        self.again(|s| {
            found = Some(each(s)?);
            Ok(())
        })?;
        found.map_or_else(|| internal("a loop that finds nothing"), Ok)
    }

    /// Asks a chain for as many values as are `left` to be left out.
    fn leave_out(&mut self, of: &Lazy, left: Local, ty: Ty, out: &[Local], end: &End) -> R<()> {
        self.again(|s| {
            s.one_less(left, &End::leave());
            s.pull(of, ty, out, &end.deeper())?;
            s.drop_words(out, ty)
        })
    }

    /// Whether values of type `ty` can be left out without asking for them: they stay in their
    /// lists or own nothing, and no function is called for them.
    fn jumps(&self, lazy: &Lazy, ty: Ty) -> bool {
        let parts = ty.tuple_parts();
        match (lazy, parts) {
            (Lazy::List { stays, .. }, _) => *stays || !self.layouts.is_owned(ty),
            (Lazy::Places { .. } | Lazy::Numbers { .. }, _) => true,
            (Lazy::Enumerate { of, .. }, Some([_, of_it])) => self.jumps(of, *of_it),
            (Lazy::Zip { a, b, first }, Some([_, second])) => {
                self.jumps(a, *first) && self.jumps(b, *second)
            }
            (Lazy::Take { of, .. }, _) => self.jumps(of, ty),
            _ => false,
        }
    }

    /// Goes on behind the next values of such a chain, as many as are `left`, or to its end.
    fn go_behind(&mut self, lazy: &Lazy, left: Local) {
        // No list is as long as that, and a multiple of it still is a number.
        const FAR: i64 = 1 << 40;
        let is_far = Expr::bin(Bin::Gt, Expr::Get(left), Expr::Const(FAR));
        let far = vec![Stmt::Set(left, Expr::Const(FAR))];
        self.out.push(Stmt::If(is_far, far, Vec::new()));
        let around = std::mem::take(&mut self.out);
        self.leave_behind(lazy, left);
        self.set(left, Expr::Const(0));
        let steps = std::mem::replace(&mut self.out, around);
        let is_some = Expr::bin(Bin::Gt, Expr::Get(left), Expr::Const(0));
        self.out.push(Stmt::If(is_some, steps, Vec::new()));
    }

    fn leave_behind(&mut self, lazy: &Lazy, left: Local) {
        match lazy {
            Lazy::List { at, end, step, .. } | Lazy::Places { at, end, step, .. } => {
                let bytes = Expr::bin(Bin::Mul, Expr::Get(left), Expr::Const(*step));
                self.set(*at, Expr::bin(Bin::Add, Expr::Get(*at), bytes));
                let past = if *step > 0 { Bin::Gt } else { Bin::Lt };
                let is_past = Expr::bin(past, Expr::Get(*at), end.clone());
                let back = vec![Stmt::Set(*at, end.clone())];
                self.out.push(Stmt::If(is_past, back, Vec::new()));
            }
            Lazy::Numbers {
                x,
                step,
                left: of_all,
            } => {
                let more = Expr::bin(Bin::Mul, Expr::Get(left), step.clone());
                self.set(*x, Expr::bin(Bin::Add, Expr::Get(*x), more));
                if let Some(all) = of_all {
                    self.set(*all, Expr::bin(Bin::Sub, Expr::Get(*all), Expr::Get(left)));
                }
            }
            Lazy::Enumerate { of, i, step } => {
                let more = Expr::bin(Bin::Mul, Expr::Get(left), Expr::Const(*step));
                self.set(*i, Expr::bin(Bin::Add, Expr::Get(*i), more));
                self.leave_behind(of, left);
            }
            Lazy::Zip { a, b, .. } => {
                self.leave_behind(a, left);
                self.leave_behind(b, left);
            }
            Lazy::Take { of, left: some } => {
                self.set(
                    *some,
                    Expr::bin(Bin::Sub, Expr::Get(*some), Expr::Get(left)),
                );
                self.leave_behind(of, left);
            }
            _ => {}
        }
    }

    /// Does what is to be done at the end if nothing is left to be counted.
    fn one_less(&mut self, left: Local, end: &End) {
        let is_over = Expr::bin(Bin::Le, Expr::Get(left), Expr::Const(0));
        self.out.push(Stmt::If(is_over, end.stmts(), Vec::new()));
        self.set(left, add(Expr::Get(left), -1));
    }

    fn leaves_if(&mut self, cond: Expr) {
        self.out
            .push(Stmt::If(cond, vec![Stmt::Break(0)], Vec::new()));
    }

    /// Goes back to the start of a list behind its last element.
    fn around(&mut self, list: &Expr, at: Local, last: &Expr, end: &End) {
        let is_over = Expr::bin(Bin::Eq, Expr::Get(at), last.clone());
        let is_empty = is_over.clone();
        let again = vec![
            Stmt::Set(at, add(list.clone(), 8)),
            Stmt::If(is_empty, end.stmts(), Vec::new()),
        ];
        self.out.push(Stmt::If(is_over, again, Vec::new()));
    }

    /// What `step_by` leaves out before the next value.
    fn step_over(&mut self, of: &Rc<Lazy>, n: &Expr, has_begun: Local) -> Lazy {
        let left = self.word_local();
        let between = Expr::bin(Bin::Mul, add(n.clone(), -1), Expr::Get(has_begun));
        self.set(left, between);
        self.set(has_begun, Expr::Const(1));
        Lazy::Skip {
            of: of.clone(),
            left,
        }
    }

    /// A value of the first of two chains, or of the second one if there is none left. `each`
    /// gets which of them it is and what to do at its end.
    fn one_of(
        &mut self,
        is_second: Local,
        end: &End,
        mut each: impl FnMut(&mut Self, bool, &End) -> R<()>,
    ) -> R<()> {
        self.again(|s| {
            let first = s.aside(|s| {
                let next = End {
                    first: vec![Stmt::Set(is_second, Expr::Const(1))],
                    goes_on: true,
                    depth: 0,
                };
                each(s, true, &next)?;
                s.out.push(Stmt::Break(0));
                Ok(())
            })?;
            s.out
                .push(Stmt::If(Expr::Get(is_second), Vec::new(), first));
            each(s, false, &end.deeper())?;
            s.out.push(Stmt::Break(0));
            Ok(())
        })
    }

    /// Puts the next value into `out`, or does what is to be done at the end. The value is of
    /// type `ty`.
    pub(super) fn pull(&mut self, lazy: &Lazy, ty: Ty, out: &[Local], end: &End) -> R<()> {
        let option = |t: Ty| Ty::with_args("option", &[t]);
        // What is copied anyway need not be copied before a function has looked at it.
        let is_seen = matches!(
            lazy,
            Lazy::Filter { .. } | Lazy::SkipWhile { .. } | Lazy::Inspect { .. }
        );
        if (self.layouts.is_owned(ty) || is_seen && out.len() > 1) && self.lends(lazy, ty) {
            let place = self.look(lazy, ty, end)?;
            let words = self.clone_of(ty, place)?;
            self.put(out, words);
            return Ok(());
        }
        match lazy {
            Lazy::Next { symbol, at } => {
                let callee = Callee::Fn(symbol.clone());
                let words = self.result_of(callee, vec![at.clone()], option(ty))?;
                self.unpacked(words, ty, out, end)
            }
            Lazy::List {
                at,
                end: last,
                step,
                ..
            } => {
                let is_over = Expr::bin(Bin::Eq, Expr::Get(*at), last.clone());
                self.out.push(Stmt::If(is_over, end.stmts(), Vec::new()));
                let words = self.read(Place::at(Expr::Get(*at)), ty)?;
                self.put(out, words);
                self.set(*at, add(Expr::Get(*at), *step));
                Ok(())
            }
            Lazy::Places {
                at,
                end: last,
                step,
                ..
            } => {
                let is_over = Expr::bin(Bin::Eq, Expr::Get(*at), last.clone());
                self.out.push(Stmt::If(is_over, end.stmts(), Vec::new()));
                self.set(out[0], Expr::Get(*at));
                self.set(*at, add(Expr::Get(*at), *step));
                Ok(())
            }
            Lazy::Cycle {
                list,
                at,
                end: last,
                step,
            } => {
                self.around(list, *at, last, end);
                let words = self.read(Place::at(Expr::Get(*at)), ty)?;
                self.put(out, words);
                self.set(*at, add(Expr::Get(*at), *step));
                Ok(())
            }
            Lazy::Numbers { x, step, left } => {
                if let Some(left) = left {
                    let is_over = Expr::bin(Bin::Le, Expr::Get(*left), Expr::Const(0));
                    self.out.push(Stmt::If(is_over, end.stmts(), Vec::new()));
                    self.set(*left, add(Expr::Get(*left), -1));
                }
                self.set(out[0], Expr::Get(*x));
                self.set(*x, Expr::bin(Bin::Add, Expr::Get(*x), step.clone()));
                if ty == Ty::Char && left.is_none() {
                    // The numbers from D800 to DFFF are no characters.
                    let is_none = Expr::bin(Bin::Eq, Expr::Get(*x), Expr::Const(0xD800));
                    let after = vec![Stmt::Set(*x, Expr::Const(0xE000))];
                    self.out.push(Stmt::If(is_none, after, Vec::new()));
                }
                Ok(())
            }
            Lazy::Made { f, may_end } => {
                if *may_end {
                    let words = self.made_by(*f, Vec::new(), option(ty))?;
                    return self.unpacked(words, ty, out, end);
                }
                let words = self.made_by(*f, Vec::new(), ty)?;
                self.put(out, words);
                Ok(())
            }
            Lazy::Repeat { place } => {
                let words = self.clone_of(ty, place.clone())?;
                self.put(out, words);
                Ok(())
            }
            Lazy::Successors { state, f } => {
                let whole = option(ty);
                let words = self.read(state.clone(), whole)?;
                self.unpacked(words, ty, out, end)?;
                // While the function runs the value is here and not there.
                self.write(state.part(0, 1), vec![Expr::Const(0)])?;
                let word = self.borrowed(in_locals(out), ty)?;
                let mut next = self.made_by(*f, vec![word], whole)?;
                self.hold_all(&mut next);
                self.write(state.clone(), next)
            }
            Lazy::Map { of, from, f } => {
                let value = self.next_of(of, *from, f.lent, end)?;
                let words = self.made_of(*f, value, *from, ty)?;
                self.put(out, words);
                Ok(())
            }
            Lazy::Filter { of, f, ends } => {
                if *ends {
                    self.pull(of, ty, out, end)?;
                    let fits = self.says(*f, &in_locals(out), ty)?;
                    let mut no = self.aside(|s| s.drop_words(out, ty))?;
                    no.extend(end.stmts());
                    self.out.push(Stmt::If(fits, Vec::new(), no));
                    return Ok(());
                }
                self.again(|s| {
                    s.pull(of, ty, out, &end.deeper())?;
                    let fits = s.says(*f, &in_locals(out), ty)?;
                    let no = s.aside(|s| s.drop_words(out, ty))?;
                    s.out.push(Stmt::If(fits, vec![Stmt::Break(0)], no));
                    Ok(())
                })
            }
            Lazy::FilterMap { of, from, f, ends } => {
                if *ends {
                    let value = self.next_of(of, *from, f.lent, end)?;
                    let words = self.made_of(*f, value, *from, option(ty))?;
                    return self.unpacked(words, ty, out, end);
                }
                self.again(|s| {
                    let value = s.next_of(of, *from, f.lent, &end.deeper())?;
                    let words = s.made_of(*f, value, *from, option(ty))?;
                    let next = End {
                        goes_on: true,
                        ..End::leave()
                    };
                    s.unpacked(words, ty, out, &next)?;
                    s.out.push(Stmt::Break(0));
                    Ok(())
                })
            }
            Lazy::Take { of, left } => {
                self.one_less(*left, end);
                self.pull(of, ty, out, end)
            }
            Lazy::Skip { of, left } => {
                match self.jumps(of, ty) {
                    true => self.go_behind(of, *left),
                    false => self.leave_out(of, *left, ty, out, end)?,
                }
                self.pull(of, ty, out, end)
            }
            Lazy::After {
                of,
                other,
                second,
                left,
            } => {
                let value = self.locals_of(*second)?;
                self.leave_out(other, *left, *second, &value, end)?;
                self.pull(of, ty, out, end)
            }
            Lazy::Again { of, starts, ends } => {
                self.set(*ends, Expr::Const(0));
                self.again(|s| {
                    // Behind the last value it begins again, and if there is none then, it is over.
                    let is_over = Expr::bin(Bin::Eq, Expr::Get(*ends), Expr::Const(2));
                    s.out
                        .push(Stmt::If(is_over, end.deeper().stmts(), Vec::new()));
                    let mut again = vec![Stmt::Set(*ends, add(Expr::Get(*ends), 1))];
                    let restored = starts
                        .iter()
                        .map(|(l, start)| Stmt::Set(*l, Expr::Get(*start)));
                    again.extend(restored);
                    s.pull(of, ty, out, &End::next_round(again))?;
                    s.out.push(Stmt::Break(0));
                    Ok(())
                })
            }
            Lazy::SkipWhile { of, f, is_over } => self.again(|s| {
                s.pull(of, ty, out, &end.deeper())?;
                s.leaves_if(Expr::Get(*is_over));
                let skips = s.says(*f, &in_locals(out), ty)?;
                let yes = s.aside(|s| s.drop_words(out, ty))?;
                let no = vec![Stmt::Set(*is_over, Expr::Const(1)), Stmt::Break(0)];
                s.out.push(Stmt::If(skips, yes, no));
                Ok(())
            }),
            Lazy::StepBy { of, n, has_begun } => {
                let skip = self.step_over(of, n, *has_begun);
                self.pull(&skip, ty, out, end)
            }
            Lazy::Enumerate { of, i, step } => {
                let [_, inner] = ty.tuple_parts().unwrap_or(&[]) else {
                    return internal("no pair");
                };
                self.pull(of, *inner, &out[1..], end)?;
                self.set(out[0], Expr::Get(*i));
                self.set(*i, add(Expr::Get(*i), *step));
                Ok(())
            }
            Lazy::Inspect { of, f } => {
                self.pull(of, ty, out, end)?;
                let word = self.borrowed(in_locals(out), ty)?;
                self.made_by(*f, vec![word], Ty::Unit)?;
                Ok(())
            }
            Lazy::Zip { a, b, first } => {
                let [_, second] = ty.tuple_parts().unwrap_or(&[]) else {
                    return internal("no pair");
                };
                let (left, right) = out.split_at(self.layouts.width(*first)?);
                self.pull(a, *first, left, end)?;
                let mut unfit = self.aside(|s| s.drop_words(left, *first))?;
                unfit.extend(end.first.clone());
                let end = End {
                    first: unfit,
                    ..end.clone()
                };
                self.pull(b, *second, right, &end)
            }
            Lazy::Chain { a, b, is_second } => self.one_of(*is_second, end, |s, is_first, end| {
                s.pull(if is_first { a } else { b }, ty, out, end)
            }),
            Lazy::Present { of, from } => {
                let shape = self.layouts.shape(*from)?;
                // `none` comes before `some`, and `ok` before `err`.
                let good = usize::from(matches!(from, Ty::Named("option", _)));
                let at = shape.members[good].first().map_or(1, |p| p.at);
                self.again(|s| {
                    let value = s.locals_of(*from)?;
                    s.pull(of, *from, &value, &end.deeper())?;
                    let is_good = Expr::bin(Bin::Eq, Expr::Get(value[0]), Expr::Const(good as i64));
                    let mut no = s.aside(|s| s.drop_words(&value, *from))?;
                    no.push(Stmt::Continue(0));
                    s.out.push(Stmt::If(is_good, Vec::new(), no));
                    let inside = &value[at..at + out.len()];
                    s.put(out, inside.iter().map(|l| Expr::Get(*l)).collect());
                    s.out.push(Stmt::Break(0));
                    Ok(())
                })
            }
            Lazy::Scan { of, from, state, f } => {
                let value = self.locals_of(*from)?;
                self.pull(of, *from, &value, end)?;
                let mut words = vec![state.clone()];
                words.extend(value.iter().map(|l| Expr::Get(*l)));
                let words = self.made_by(*f, words, option(ty))?;
                self.unpacked(words, ty, out, end)
            }
            Lazy::Peekable { of, state, value } => {
                let whole = option(ty);
                let ready = self.aside(|s| {
                    s.set(*state, Expr::Const(0));
                    let words = s.read(value.clone(), whole)?;
                    s.unpacked(words, ty, out, end)?;
                    s.write(value.part(0, 1), vec![Expr::Const(0)])
                })?;
                let not = self.aside(|s| s.pull(of, ty, out, end))?;
                self.out.push(Stmt::If(Expr::Get(*state), ready, not));
                Ok(())
            }
            Lazy::Nested(nested) => self.pull_nested(nested, ty, out, end),
            Lazy::Flat {
                of,
                from,
                f,
                list,
                at,
                step,
            } => {
                self.again(|s| {
                    let bytes = Expr::bin(Bin::Mul, Expr::Get(*list).load(0), Expr::Const(*step));
                    let last = Expr::bin(Bin::Add, add(Expr::Get(*list), 8), bytes);
                    let is_left = Expr::bin(Bin::Ne, Expr::Get(*at), last);
                    let some = s.aside(|s| {
                        let words = s.read(Place::at(Expr::Get(*at)), ty)?;
                        s.put(out, words);
                        s.set(*at, add(Expr::Get(*at), *step));
                        s.out.push(Stmt::Break(0));
                        Ok(())
                    })?;
                    s.out.push(Stmt::If(is_left, some, Vec::new()));
                    let looks = f.is_some_and(|f| f.lent);
                    let value = s.next_of(of, *from, looks, &end.deeper())?;
                    let mut words = match f {
                        Some(f) => s.made_of(*f, value, *from, Ty::Vec(ty.leak()))?,
                        None => s.read(value.place, *from)?,
                    };
                    let mut new = words.remove(0);
                    s.hold(&mut new);
                    // Its elements are gone already.
                    let free = s.runtime("__drop_list", vec![Expr::Get(*list)]);
                    s.out.push(Stmt::Do(free));
                    s.set(*list, new);
                    s.set(*at, add(Expr::Get(*list), 8));
                    Ok(())
                })
            }
        }
    }

    // ---- what comes last ------------------------------------------------------

    /// Goes through all values of `n`; `each` gets the locals of one and their type, and leaves
    /// the loop with a `break`.
    fn go_through(
        &mut self,
        n: &'a Node,
        each: impl FnOnce(&mut Self, &[Local], Ty) -> R<()>,
    ) -> R<()> {
        let ty = self.values_of(self.ty(n)?)?;
        let mark = self.vars.len();
        let lazy = self.open(n)?;
        let out = self.locals_of(ty)?;
        self.again(|s| {
            s.pull(&lazy, ty, &out, &End::leave())?;
            each(s, &out, ty)
        })?;
        self.chain_is_over(mark, &mut [])
    }

    /// Whoever asked for all values has the chain, whose variables start at `mark`: what it did
    /// not give goes before the result is used. What was only made to be looked at stays until
    /// the statement is over.
    pub(super) fn chain_is_over(&mut self, mark: usize, result: &mut [Expr]) -> R<()> {
        if !self.types.has_destructors() {
            return Ok(());
        }
        let is_own = |v: &usize| self.vars[*v].is_rest || self.vars[*v].is_of_chain;
        let own: Vec<usize> = (mark..self.vars.len()).rev().filter(is_own).collect();
        self.after(result, |s| {
            for v in own {
                if s.is_full(v) {
                    s.free_var(v)?;
                    let width = s.layouts.width(s.vars[v].ty)?;
                    s.moved(v, 0, width);
                }
            }
            Ok(())
        })
    }

    /// Puts something that a chain has for itself into a block of the frame.
    fn in_chain(&mut self, values: Vec<Expr>, ty: Ty) -> R<Expr> {
        let at = self.in_block(values, ty)?;
        if let Some(v) = self.vars.last_mut() {
            v.is_of_chain = true;
        }
        Ok(at)
    }

    /// The same for a chain that is ready. `looks` says that `each` need not take the values
    /// over.
    fn all_of(
        &mut self,
        lazy: &Lazy,
        ty: Ty,
        looks: bool,
        each: impl FnOnce(&mut Self, Given, Ty) -> R<()>,
    ) -> R<()> {
        self.again(|s| {
            let value = s.next_of(lazy, ty, looks, &End::leave())?;
            each(s, value, ty)
        })
    }

    /// The word of a list of all values, which is freed with the statement.
    pub(super) fn collected(&mut self, n: &'a Node) -> R<Expr> {
        let elem = self.values_of(self.ty(n)?)?;
        let words = self.all_in_list(n)?;
        Ok(self.kept(words, Ty::Vec(elem.leak()))?.place.word(0))
    }

    /// A list of all values.
    fn all_in_list(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        let elem = self.values_of(self.ty(n)?)?;
        let var = self.vars.len();
        let ty = Ty::Vec(elem.leak());
        let at = self.in_block(vec![Expr::Text(String::new())], ty)?;
        self.go_through(n, |s, value, ty| {
            let mut words = vec![at.clone()];
            words.extend(value.iter().map(|l| Expr::Get(*l)));
            let push = s.library("std::vec::push", Ty::leak_all(&[ty]), words);
            s.out.push(Stmt::Do(push));
            Ok(())
        })?;
        self.take(Spot {
            place: Place::at(at),
            ty,
            owner: Some((var, 0)),
            held: false,
        })
    }

    /// Sees to it that the next value of a chain is ready, if there is one, and gives where.
    fn looked_ahead(&mut self, lazy: &Lazy, ty: Ty) -> R<Place> {
        let Lazy::Peekable { of, state, value } = lazy else {
            return internal("a look at the next value of a chain that keeps none");
        };
        let width = self.layouts.width(ty)?;
        let next = self.word_locals(width);
        let at = self.payload(ty)?;
        let find = self.aside(|s| {
            s.again(|s| {
                s.set(*state, Expr::Const(1));
                s.write(value.part(0, 1), vec![Expr::Const(0)])?;
                s.pull(of, ty, &next, &End::leave())?;
                s.write(value.part(0, 1), vec![Expr::Const(1)])?;
                let words = next.iter().map(|l| Expr::Get(*l)).collect();
                s.write(value.part(at, width), words)?;
                s.out.push(Stmt::Break(0));
                Ok(())
            })
        })?;
        self.out.push(Stmt::If(Expr::Get(*state), Vec::new(), find));
        Ok(value.clone())
    }

    /// `it.peek()`, a copy of the next value, and `it.next_if(f)`.
    fn peeked(&mut self, n: &'a Node, function: &str) -> R<Vec<Expr>> {
        let whole = self.ty(n)?;
        let ty = self.values_of(self.ty(&n.kids[0])?)?;
        let lazy = self.open(&n.kids[0])?;
        let place = self.looked_ahead(&lazy, ty)?;
        if function == "peek" {
            return self.clone_of(whole, place);
        }
        let f = self.function_in(&n.kids[1])?;
        let result = {
            let width = self.layouts.width(whole)?;
            self.word_locals(width)
        };
        self.set(result[0], Expr::Const(0));
        let (at, width) = (self.payload(ty)?, self.layouts.width(ty)?);
        let some = self.aside(|s| {
            let word = s.borrowed(place.part(at, width), ty)?;
            let said = s.made_by(f, vec![word], Ty::Bool)?.remove(0);
            let taken = s.aside(|s| {
                let words = s.read(place.clone(), whole)?;
                s.put(&result, words);
                s.write(place.part(0, 1), vec![Expr::Const(0)])?;
                if let Lazy::Peekable { state, .. } = &*lazy {
                    s.set(*state, Expr::Const(0));
                }
                Ok(())
            })?;
            s.out.push(Stmt::If(said, taken, Vec::new()));
            Ok(())
        })?;
        self.out.push(Stmt::If(place.word(0), some, Vec::new()));
        Ok(result.into_iter().map(Expr::Get).collect())
    }

    /// A list of what is in the values, up to the first that went wrong or has nothing in it,
    /// which is the result then.
    fn all_good(&mut self, n: &'a Node, function: &str) -> R<Vec<Expr>> {
        let ret = self.ty(n)?;
        let (whole, from) = (
            self.layouts.shape(ret)?,
            self.values_of(self.ty(&n.kids[0])?)?,
        );
        // `ok` comes before `err`, and `none` before `some`.
        let (good, bad) = if function == "all_ok" { (0, 1) } else { (1, 0) };
        let one = self.layouts.shape(from)?;
        let part = one.members[good][0];
        // Where it shows, the list goes after what the values come from, with the statement.
        let shows = self.types.shows_end(part.ty);
        let empty = vec![Expr::Text(String::new())];
        let list = if shows {
            Place::at(self.in_block(empty, Ty::Vec(part.ty.leak()))?)
        } else {
            let list = Place::at(Expr::Addr(self.local(1, false), 0));
            self.write(list.clone(), empty)?;
            list
        };
        let failed = self.zero();
        let result = self.word_locals(whole.width);
        for l in &result {
            self.set(*l, Expr::Const(0));
        }
        self.go_through(&n.kids[0], |s, value, _| {
            let fits = Expr::bin(Bin::Eq, Expr::Get(value[0]), Expr::Const(good as i64));
            let mut words = vec![list.address()?];
            words.extend(
                value[part.at..part.at + part.width]
                    .iter()
                    .map(|l| Expr::Get(*l)),
            );
            let push = s.aside(|s| {
                let push = s.library("std::vec::push", Ty::leak_all(&[part.ty]), words);
                s.out.push(Stmt::Do(push));
                Ok(())
            })?;
            let mut stop = vec![
                Stmt::Set(failed, Expr::Const(1)),
                Stmt::Set(result[0], Expr::Const(bad as i64)),
            ];
            for (a, b) in one.members[bad].iter().zip(&whole.members[bad]) {
                for k in 0..a.width {
                    stop.push(Stmt::Set(result[b.at + k], Expr::Get(value[a.at + k])));
                }
            }
            stop.push(Stmt::Break(0));
            s.out.push(Stmt::If(fits, push, stop));
            Ok(())
        })?;
        let unused = self.aside(|s| match shows {
            true => Ok(()),
            false => s.drop_value(&list, Ty::Vec(part.ty.leak())),
        })?;
        let at = whole.members[good][0].at;
        let mut all = vec![
            Stmt::Set(result[0], Expr::Const(good as i64)),
            Stmt::Set(result[at], list.word(0)),
        ];
        if shows {
            all.extend(self.aside(|s| s.write(list.clone(), vec![Expr::Const(0)]))?);
        }
        self.out.push(Stmt::If(Expr::Get(failed), unused, all));
        Ok(result.into_iter().map(Expr::Get).collect())
    }

    /// The sum or the product of what is in the values, which ends with the first that went
    /// wrong or has nothing in it: the library works it out for a list up to that one.
    fn total_of_good(&mut self, n: &'a Node, function: &str) -> R<Vec<Expr>> {
        let Some((full, types)) = self.target(n) else {
            return internal("a sum without a function");
        };
        let good = i64::from(function.ends_with("_some"));
        let list = &n.kids[0];
        let elem = self.values_of(self.ty(list)?)?;
        let ty = Ty::Vec(elem.leak());
        let at = self.in_block(vec![Expr::Text(String::new())], ty)?;
        self.go_through(list, |s, value, ty| {
            let mut words = vec![at.clone()];
            words.extend(value.iter().map(|l| Expr::Get(*l)));
            let push = s.library("std::vec::push", Ty::leak_all(&[ty]), words);
            s.out.push(Stmt::Do(push));
            let is_good = Expr::bin(Bin::Eq, Expr::Get(value[0]), Expr::Const(good));
            s.out
                .push(Stmt::If(is_good, Vec::new(), vec![Stmt::Break(0)]));
            Ok(())
        })?;
        let ret = self.ty(n)?;
        let callee = Callee::Fn(self.symbol_of(full, types));
        let mut words = self.result_of(callee, vec![Place::at(at).word(0)], ret)?;
        self.hold_all(&mut words);
        Ok(words)
    }

    /// How many values there are.
    pub(super) fn count_of(&mut self, n: &'a Node) -> R<Expr> {
        let ty = self.values_of(self.ty(n)?)?;
        let mark = self.vars.len();
        let lazy = self.open(n)?;
        let count = self.zero();
        self.all_of(&lazy, ty, true, |s, value, ty| {
            let free = s.unasked(&value, ty)?;
            s.out.extend(free);
            s.set(count, add(Expr::Get(count), 1));
            Ok(())
        })?;
        self.chain_is_over(mark, &mut [])?;
        Ok(Expr::Get(count))
    }

    /// A call of one of the functions of `iter` that give something else than a chain.
    pub(super) fn chain_ends(&mut self, n: &'a Node, function: &str) -> R<Vec<Expr>> {
        let ret = self.ty(n)?;
        match function {
            "to_vec" => return self.all_in_list(&n.kids[0]),
            "peek" | "next_if" => return self.peeked(n, function),
            "all_ok" | "all_some" => return self.all_good(n, function),
            "sum_ok" | "sum_some" | "product_ok" | "product_some" => {
                return self.total_of_good(n, function)
            }
            _ => {}
        }
        let from = self.values_of(self.ty(&n.kids[0])?)?;
        let mark = self.vars.len();
        let is_back = matches!(function, "rfind" | "nth_back");
        let lazy = match is_back {
            true => self.open_back(&n.kids[0])?,
            false => self.open_from(&n.kids[0], check::goes_on_after(function))?,
        };
        let function = match function {
            "rfind" => "find",
            "nth_back" => "get",
            _ => function,
        };
        let width = self.layouts.width(ret)?;
        let result = self.word_locals(width);
        let words =
            |value: &[Local]| -> Vec<Expr> { value.iter().map(|l| Expr::Get(*l)).collect() };
        if function == "fold" {
            let start = self.value_of(&n.kids[1], ret)?;
            self.put(&result, start);
            let f = self.function_in(&n.kids[2])?;
            let lent = self.only_looks(n, 2);
            self.all_of(&lazy, from, lent, |s, value, ty| {
                let mut args = words(&result);
                match lent {
                    true => args.push(s.borrowed(value.place.clone(), ty)?),
                    false => args.extend(s.read(value.place.clone(), ty)?),
                }
                let mut made = s.made_by(f, args, ret)?;
                s.hold_all(&mut made);
                if lent {
                    let free = s.unasked(&value, ty)?;
                    s.out.extend(free);
                }
                s.put(&result, made);
                Ok(())
            })?;
            let mut made = words(&result);
            self.chain_is_over(mark, &mut made)?;
            return Ok(made);
        }
        for l in &result {
            self.set(*l, Expr::Const(0));
        }
        let arg = match function {
            "next" | "first" => None,
            "get" => Some(self.number_in(&n.kids[1])?),
            _ => Some(self.function_in(&n.kids[1])?),
        };
        // `some` of a value.
        let found = |s: &mut Self, value: Vec<Expr>| -> R<Vec<Stmt>> {
            let at = match ret {
                Ty::Named("option", [t]) => s.payload(*t)?,
                _ => return internal("no `option`"),
            };
            let mut stmts = vec![Stmt::Set(result[0], Expr::Const(1))];
            for (l, w) in result[at..].iter().zip(value) {
                stmts.push(Stmt::Set(*l, w));
            }
            stmts.push(Stmt::Break(0));
            Ok(stmts)
        };
        let counted = self.zero();
        let lent = self.only_looks(n, 1);
        if function == "all" {
            self.set(result[0], Expr::Const(1));
        }
        let looks = lent || matches!(function, "get" | "find");
        self.all_of(&lazy, from, looks, |s, value, ty| {
            let Some(arg) = arg else {
                let words = s.taken_over(&value, ty)?;
                let stmts = found(s, words)?;
                s.out.extend(stmts);
                return Ok(());
            };
            match function {
                "get" => {
                    let is_it = is_zero(Expr::Get(arg));
                    let yes = s.aside(|s| {
                        let words = s.taken_over(&value, ty)?;
                        let stmts = found(s, words)?;
                        s.out.extend(stmts);
                        Ok(())
                    })?;
                    let mut no = s.unasked(&value, ty)?;
                    no.push(Stmt::Set(arg, add(Expr::Get(arg), -1)));
                    s.out.push(Stmt::If(is_it, yes, no));
                }
                "find" => {
                    let is_it = s.says(arg, &value.place, ty)?;
                    let yes = s.aside(|s| {
                        let words = s.taken_over(&value, ty)?;
                        let stmts = found(s, words)?;
                        s.out.extend(stmts);
                        Ok(())
                    })?;
                    let no = s.unasked(&value, ty)?;
                    s.out.push(Stmt::If(is_it, yes, no));
                }
                "find_map" => {
                    let mut made = s.made_of(Function { at: arg, lent }, value, ty, ret)?;
                    s.hold_all(&mut made);
                    let mut yes: Vec<Stmt> = result
                        .iter()
                        .zip(&made)
                        .map(|(l, w)| Stmt::Set(*l, w.clone()))
                        .collect();
                    yes.push(Stmt::Break(0));
                    s.out.push(Stmt::If(made[0].clone(), yes, Vec::new()));
                }
                "position" | "any" | "all" => {
                    let mut said = s
                        .made_of(Function { at: arg, lent }, value, ty, Ty::Bool)?
                        .remove(0);
                    s.hold(&mut said);
                    let (yes, no) = match function {
                        "position" => {
                            let next = vec![Stmt::Set(counted, add(Expr::Get(counted), 1))];
                            (found(s, vec![Expr::Get(counted)])?, next)
                        }
                        "any" => (
                            vec![Stmt::Set(result[0], Expr::Const(1)), Stmt::Break(0)],
                            Vec::new(),
                        ),
                        _ => (
                            Vec::new(),
                            vec![Stmt::Set(result[0], Expr::Const(0)), Stmt::Break(0)],
                        ),
                    };
                    s.out.push(Stmt::If(said, yes, no));
                }
                "for_each" => {
                    s.made_of(Function { at: arg, lent }, value, ty, Ty::Unit)?;
                }
                _ => return internal(format!("no end of a chain is called `{function}`")),
            }
            Ok(())
        })?;
        if function == "for_each" {
            self.chain_is_over(mark, &mut [])?;
        }
        Ok(words(&result))
    }

    /// `for x in chain { }`, and a loop over a type of the program that says with `into_iter`
    /// what it goes through.
    pub(super) fn for_chain(&mut self, s: &'a Node) -> R<()> {
        let mark = self.vars.len();
        let (first, second) = names::of_loop(&s.val);
        let ty = self.ty(s)?;
        let own = gone_through(self.types, self.ty(&s.kids[0])?.target());
        let is_own = matches!(self.target(s), Some((name, _)) if name.ends_with("::into_iter"));
        let lazy = match own.filter(|_| is_own) {
            Some((function, gives)) => {
                let of = self.ty(&s.kids[0])?.target();
                let Ty::Named(_, types) = of else {
                    return internal("a loop over nothing");
                };
                let word = self.lend(&s.kids[0], of)?;
                let symbol = self.symbol_of(function, types);
                let values = self.result_of(Callee::Fn(symbol), vec![word], gives)?;
                Rc::new(self.source_of(values, gives)?)
            }
            None => self.with_zips(&s.kids[0], true, |l| l.open(&s.kids[0]))?,
        };
        // There may be no copy of what is behind a `dyn`.
        let has_object = !matches!(ty, Ty::Ref(..)) && self.types.has_object(ty).is_some();
        let looks = has_object && self.lends(&lazy, ty);
        let i = match first {
            Some(name) if name != "_" => Some((name, self.zero())),
            _ => None,
        };
        let width = self.layouts.width(ty)?;
        let out = self.word_locals(width);
        self.enter_loop(&s.kids[1..], None)?;
        if let Some(l) = self.loops.last_mut() {
            l.hidden.stays = true;
        }
        let body = self.aside(|l| {
            let seen = match looks {
                true => Some(l.look(&lazy, ty, &End::leave())?),
                false => {
                    l.pull(&lazy, ty, &out, &End::leave())?;
                    None
                }
            };
            let mark = l.vars.len();
            if let Some((name, i)) = i {
                let mut now = Expr::Get(i);
                l.hold(&mut now);
                l.set(i, add(Expr::Get(i), 1));
                l.vars
                    .push(Var::plain(name, Ty::I64, Place::Words(vec![now])));
            }
            match seen {
                Some(place) => {
                    let seen = Ty::Ref(ty.leak(), false);
                    l.declare_seen(second, seen, place, Self::name_place)?;
                }
                None => {
                    let values = out.iter().map(|o| Expr::Get(*o)).collect();
                    l.declare_given(second, ty, values)?;
                }
            }
            l.block(&s.kids[1])?;
            l.leave(mark)?;
            if !l.flow.stopped {
                l.end_round()?;
            }
            Ok(())
        })?;
        self.out.push(Stmt::Loop {
            cond: Expr::Const(1),
            body,
            next: Vec::new(),
        });
        self.leave_loop(true);
        self.leave(mark)
    }

    /// What a function gave for a loop to go through: a list, or a value with `next`.
    fn source_of(&mut self, values: Vec<Expr>, ty: Ty) -> R<Lazy> {
        if let (Some(_), Ty::Named(name, types)) = (given_by(self.types, ty), ty) {
            let at = self.in_chain(values, ty)?;
            let next = crate::types::intern(&format!("{name}::next"));
            let symbol = self.symbol_of(next, types);
            return Ok(Lazy::Next { symbol, at });
        }
        let Ty::Vec(elem) = ty else {
            return internal(format!("a loop over `{}`", ty.name()));
        };
        let step = 8 * self.layouts.stride(*elem)? as i64;
        let mut list = values
            .into_iter()
            .next()
            .unwrap_or(Expr::Text(String::new()));
        self.hold(&mut list);
        let at = self.word_local();
        let end = self.end_of(&list, step);
        self.set(at, add(list.clone(), 8));
        let len = list.clone().load(0);
        self.vars.push(Var {
            owners: vec![0],
            is_rest: true,
            ..Var::plain("", ty, Place::Words(vec![list, Expr::Get(at)]))
        });
        Ok(Lazy::List {
            at,
            end,
            step,
            stays: false,
            len,
        })
    }

    /// `let mut numbers = chain;`
    pub(super) fn let_chain(&mut self, name: &'a str, init: &'a Node, ty: Ty) -> R<()> {
        let lazy = self.open(init)?;
        self.vars.push(Var {
            lazy: Some(lazy),
            ..Var::plain(name, ty, Place::Words(Vec::new()))
        });
        Ok(())
    }
}
