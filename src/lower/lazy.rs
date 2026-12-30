//! Chains of functions that take values one by one: `numbers.map(f).filter(g).take(3)`. Such
//! a chain is no value while the program runs. What each of its functions has to remember
//! lies in locals, and the loop that goes through the values has the code of all of them in
//! it, from the last one, which asks for a value, to the first, which has it.

use std::rc::Rc;

use super::exprs::{is_place, Spot};
use super::flow::Var;
use super::values::Place;
use super::{add, internal, Lowerer, R};
use crate::ast::{Kind, Node};
use crate::check::{self, chained, given_by, gone_through};
use crate::defs::Signatures;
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
    /// The elements of a list from one address to another. `cloned` ones stay in the list.
    List {
        at: Local,
        end: Expr,
        step: i64,
        cloned: bool,
    },
    /// Where the elements of a list are, which stay there.
    Places {
        at: Local,
        end: Expr,
        step: i64,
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

/// What happens when there is no value left.
#[derive(Clone)]
struct End {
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

    /// The same inside of one more loop.
    fn deeper(&self) -> End {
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

fn is_zero(e: Expr) -> Expr {
    Expr::bin(Bin::Eq, e, Expr::Const(0))
}

/// The node that a call of a function which says nothing is about: `x.iter()`, `x.by_ref()`.
fn through(n: &Node) -> &Node {
    match (n.kind, n.target.get()) {
        (Kind::Call, Some(Ty::Named(check::SAME | "std::iter::by_ref", _))) => through(&n.kids[0]),
        _ => n,
    }
}

/// The functions that make a list of another one, value by value.
const OF_VALUES: [&str; 18] = [
    "map",
    "filter",
    "filter_map",
    "flat_map",
    "flatten",
    "take",
    "skip",
    "take_while",
    "skip_while",
    "map_while",
    "step_by",
    "enumerate",
    "zip",
    "chain",
    // The same for the places of elements that there is no copy of.
    "filter_seen",
    "enumerate_seen",
    "skip_seen",
    "take_seen",
];

/// Those of them whose function makes the values.
const MAKES: [&str; 4] = ["map", "filter_map", "flat_map", "map_while"];

/// Those that need not see all values, and those that do something for each.
const ENDS: [&str; 11] = [
    "find", "find_map", "position", "any", "all", "first", "get", "fold", "for_each", "all_ok",
    "all_some",
];

/// The name of a function of the library that is about lists.
fn list_function(full: &'static str) -> Option<&'static str> {
    full.strip_prefix("std::vec::")
        .or(full.strip_prefix("std::range::"))
}

/// The same if it makes a list of another one, value by value.
fn of_list(full: &'static str) -> Option<&'static str> {
    list_function(full).filter(|f| OF_VALUES.contains(f))
}

/// How many functions in a chain of calls for lists do something that can be seen, besides
/// giving a value, and whether one of them comes before a function that need not see all
/// values.
pub(crate) fn acting(n: &Node) -> (usize, bool) {
    let function = match (n.kind, n.target.get()) {
        (Kind::Call, Some(Ty::Named(full, _))) => list_function(full),
        _ => None,
    };
    let Some(function) = function.filter(|f| OF_VALUES.contains(f) || ENDS.contains(f)) else {
        return (0, false);
    };
    let (mut count, is_cut) = n.kids.first().map_or((0, false), acting);
    if matches!(function, "zip" | "chain") {
        count += n.kids.get(1).map_or(0, |other| acting(other).0);
    }
    let own = n.kids[1..].iter().filter(|k| check::acts(k)).count();
    let may_stop = matches!(
        function,
        "take"
            | "take_seen"
            | "take_while"
            | "map_while"
            | "zip"
            | "find"
            | "find_map"
            | "position"
            | "any"
            | "all"
            | "first"
            | "get"
            | "all_ok"
            | "all_some"
    );
    (count + own, is_cut || may_stop && count > 0)
}

/// The function that a call for lists is about, if it can be part of a chain or its end.
fn chain_function(n: &Node) -> Option<&'static str> {
    let function = match (n.kind, n.target.get()) {
        (Kind::Call, Some(Ty::Named(full, _))) => list_function(full),
        _ => None,
    };
    function.filter(|f| OF_VALUES.contains(f) || ENDS.contains(f))
}

/// Whether a call for lists is about values with a function `drop`, of which there are no
/// copies, that nobody else has: they come one by one then, and no list is made of another
/// one. `ty` gives the type of a node.
pub(crate) fn takes_values_over(
    n: &Node,
    sigs: &Signatures,
    ty: impl Fn(&Node) -> Option<Ty>,
) -> bool {
    let Some(function) = chain_function(n).filter(|_| sigs.has_destructors()) else {
        return false;
    };
    let has_drop = |list: &Node| {
        let elem = ty(list).and_then(|t| t.target().element());
        elem.is_some_and(|e| sigs.with_drop(e).is_some())
    };
    let is_made = |list: &Node| {
        let mut first = list;
        while let (Some(function), Some(before)) = (chain_function(first), first.kids.first()) {
            if MAKES.contains(&function) {
                return true;
            }
            first = before;
        }
        let is_lent = matches!(ty(first), Some(Ty::Ref(..) | Ty::Slice(..)));
        !is_lent && first.kind != Kind::Ref && !is_place(first)
    };
    let beside = n.kids.get(1).filter(|_| function == "zip");
    n.kids.first().is_some_and(|v| has_drop(v) && is_made(v))
        && beside.is_none_or(|v| !has_drop(v) || is_made(v))
}

/// Whether a function of a chain of calls for lists makes values with a function `drop`: each
/// of them goes away before the next one is made.
fn makes_ended(n: &Node, sigs: &Signatures, ty: &impl Fn(&Node) -> Option<Ty>) -> bool {
    let Some(function) = chain_function(n).filter(|_| sigs.has_destructors()) else {
        return false;
    };
    let makes = MAKES.contains(&function);
    let elem = ty(n).filter(|_| makes).and_then(|t| t.element());
    elem.is_some_and(|e| sigs.shows_end(e))
        || n.kids.first().is_some_and(|k| makes_ended(k, sigs, ty))
}

impl<'a> Lowerer<'a> {
    /// Whether values with a function `drop` come one by one through a chain.
    pub(super) fn ends_one_by_one(&self, n: &Node) -> bool {
        let ty = |n: &Node| self.ty(n).ok();
        takes_values_over(n, self.types, ty) || makes_ended(n, self.types, &ty)
    }

    /// Whether it can be seen in which order the functions of a chain of calls for lists are
    /// called, or how often: they come value by value then, as in Rust, and no list is made
    /// on the way.
    pub(super) fn shows_order(&self, n: &Node) -> bool {
        let (count, is_cut) = acting(n);
        count > 1 || is_cut || self.ends_one_by_one(n)
    }

    /// Whether a chain of calls for lists does something that can be seen, or takes over what
    /// it goes through.
    pub(super) fn is_acting(&self, n: &Node) -> bool {
        acting(n).0 > 0 || self.ends_one_by_one(n)
    }

    /// A call of a function for lists as the end of a chain, if the order can be seen.
    pub(super) fn in_order(&mut self, n: &'a Node, full: &'static str) -> R<Option<Vec<Expr>>> {
        let Some(function) = list_function(full).filter(|_| self.shows_order(n)) else {
            return Ok(None);
        };
        match ENDS.contains(&function) {
            true => self.chain_ends(n, function).map(Some),
            false => self.all_in_list(n).map(Some),
        }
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
    fn values_of(&self, ty: Ty) -> R<Ty> {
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

    fn number_in(&mut self, n: &'a Node) -> R<Local> {
        let value = self.word(n)?;
        let l = self.word_local();
        self.set(l, value);
        Ok(l)
    }

    fn zero(&mut self) -> Local {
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
        let n = through(n);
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
            if let Some(function) = name.strip_prefix("std::iter::") {
                // Whoever takes the values one by one needs no list of them.
                if function == "to_vec" {
                    return self.open(&n.kids[0]);
                }
                return self.stage(n, function, types).map(Rc::new);
            }
            if chained(self.ty(n)?).is_some() {
                return self.open_function(n, name, types);
            }
            if let Some(function) = of_list(name).filter(|_| self.is_acting(n)) {
                return self.stage(n, function, types).map(Rc::new);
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
                let place = match is_there || stays {
                    true => self.spot(n)?.place.address()?,
                    false => {
                        let values = self.value_of(n, ty)?;
                        self.in_block(values, ty)?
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
        let owner = spot
            .owner
            .filter(|_| matches!(ty, Ty::Vec(_)) && !is_place(n));
        let (list, cloned) = match owner {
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
        if !cloned {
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
            cloned: cloned && self.layouts.is_owned(elem),
        })
    }

    /// The places of the elements of a list that is only looked at.
    fn places_in(&mut self, n: &'a Node) -> R<Lazy> {
        let elem = self.values_of(self.ty(n)?)?;
        let step = 8 * self.layouts.stride(elem)? as i64;
        let spot = self.spot(n)?;
        let list = self.steady(spot.place.word(0));
        let at = self.word_local();
        let end = self.end_of(&list, step);
        self.set(at, add(list, 8));
        Ok(Lazy::Places { at, end, step })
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
        let lent = self.only_looks(n, 1);
        let seen = function.strip_suffix("_seen");
        let function = seen.unwrap_or(function);
        let of = match function {
            _ if seen.is_some() => Rc::new(self.places_in(&n.kids[0])?),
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
                let state = Place::at(self.in_block(first, ty)?);
                let f = self.function_in(&n.kids[1])?;
                return Ok(Lazy::Successors { state, f });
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
                left: self.number_in(arg()?)?,
            },
            "skip" => Lazy::Skip {
                of,
                left: self.number_in(arg()?)?,
            },
            "skip_while" => {
                let f = self.function_in(arg()?)?;
                let is_over = self.zero();
                Lazy::SkipWhile { of, f, is_over }
            }
            "step_by" => {
                let mut step = self.word(arg()?)?;
                self.hold(&mut step);
                let has_begun = self.zero();
                Lazy::StepBy {
                    of,
                    n: step,
                    has_begun,
                }
            }
            "enumerate" => Lazy::Enumerate { of, i: self.zero() },
            "inspect" => Lazy::Inspect {
                of,
                f: self.function_in(arg()?)?,
            },
            "peekable" => {
                let whole = Ty::with_args("option", &[from]);
                let none = vec![Expr::Const(0); self.layouts.width(whole)?];
                let value = Place::at(self.in_block(none, whole)?);
                let state = self.zero();
                Lazy::Peekable { of, state, value }
            }
            "zip" => Lazy::Zip {
                a: of,
                b: self.open(arg()?)?,
                first: from,
            },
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
                let state = self.in_block(start, types[1])?;
                let f = self.function_in(&n.kids[2])?;
                Lazy::Scan { of, from, state, f }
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

    /// What a function makes of a value, which is gone then.
    fn made_of(&mut self, f: Function, value: &[Local], from: Ty, ret: Ty) -> R<Vec<Expr>> {
        let words: Vec<Expr> = value.iter().map(|l| Expr::Get(*l)).collect();
        if !f.lent {
            return self.made_by(f.at, words, ret);
        }
        let word = self.borrowed(Place::Words(words), from)?;
        let mut made = self.made_by(f.at, vec![word], ret)?;
        self.after(&mut made, |s| s.drop_words(value, from))?;
        Ok(made)
    }

    /// What a function makes of the next value. One that only looks at an element of a list
    /// gets the element itself, which can have a `Cell` in it that changes.
    fn made_of_next(
        &mut self,
        of: &Lazy,
        f: Function,
        from: Ty,
        ret: Ty,
        end: &End,
    ) -> R<Vec<Expr>> {
        if let (Lazy::List { cloned: true, .. }, true) = (of, f.lent) {
            let place = self.next_element(of, end)?;
            let word = self.borrowed(place, from)?;
            return self.made_by(f.at, vec![word], ret);
        }
        let width = self.layouts.width(from)?;
        let value = self.word_locals(width);
        self.pull(of, from, &value, end)?;
        self.made_of(f, &value, from, ret)
    }

    /// Where the next element of a list is.
    fn next_element(&mut self, list: &Lazy, end: &End) -> R<Place> {
        let Lazy::List {
            at,
            end: last,
            step,
            ..
        } = list
        else {
            return internal("no list");
        };
        let is_over = Expr::bin(Bin::Eq, Expr::Get(*at), last.clone());
        self.out.push(Stmt::If(is_over, end.stmts(), Vec::new()));
        let element = self.word_local();
        self.set(element, Expr::Get(*at));
        self.set(*at, add(Expr::Get(*at), *step));
        Ok(Place::at(Expr::Get(element)))
    }

    /// Asks a function that only looks at the next value whether it is wanted. Gives what it
    /// says, what puts the value into `out` then, and what is to be done if it is not wanted. An
    /// element of a list is looked at where it is.
    fn asked(
        &mut self,
        of: &Lazy,
        f: Local,
        ty: Ty,
        out: &[Local],
        end: &End,
    ) -> R<(Expr, Vec<Stmt>, Vec<Stmt>)> {
        if let Lazy::List { cloned: true, .. } = of {
            let place = self.next_element(of, end)?;
            let word = self.borrowed(place.clone(), ty)?;
            let mut said = self.made_by(f, vec![word], Ty::Bool)?.remove(0);
            self.hold(&mut said);
            let yes = self.aside(|s| {
                let words = s.clone_of(ty, place)?;
                s.put(out, words);
                Ok(())
            })?;
            return Ok((said, yes, Vec::new()));
        }
        self.pull(of, ty, out, end)?;
        let said = self.says(f, out, ty)?;
        let no = self.aside(|s| s.drop_words(out, ty))?;
        Ok((said, Vec::new(), no))
    }

    /// Whether a function that only looks at a value says yes.
    fn says(&mut self, f: Local, value: &[Local], ty: Ty) -> R<Expr> {
        let place = Place::Words(value.iter().map(|l| Expr::Get(*l)).collect());
        let word = self.borrowed(place, ty)?;
        let mut said = self.made_by(f, vec![word], Ty::Bool)?.remove(0);
        self.hold(&mut said);
        Ok(said)
    }

    fn put(&mut self, out: &[Local], words: Vec<Expr>) {
        for (l, w) in out.iter().zip(words) {
            self.set(*l, w);
        }
    }

    /// Frees a value that nobody asked for.
    fn drop_words(&mut self, value: &[Local], ty: Ty) -> R<()> {
        let place = Place::Words(value.iter().map(|l| Expr::Get(*l)).collect());
        self.drop_value(&place, ty)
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
    fn payload(&mut self, ty: Ty) -> R<usize> {
        let shape = self.layouts.shape(Ty::with_args("option", &[ty]))?;
        Ok(shape.members[1].first().map_or(1, |p| p.at))
    }

    /// Repeats what `each` writes until it leaves the loop.
    fn again(&mut self, each: impl FnOnce(&mut Self) -> R<()>) -> R<()> {
        let body = self.aside(each)?;
        self.out.push(Stmt::Loop {
            cond: Expr::Const(1),
            body,
            next: Vec::new(),
        });
        Ok(())
    }

    /// Puts the next value into `out`, or does what is to be done at the end. The value is of
    /// type `ty`.
    fn pull(&mut self, lazy: &Lazy, ty: Ty, out: &[Local], end: &End) -> R<()> {
        let option = |t: Ty| Ty::with_args("option", &[t]);
        let locals_of = |s: &mut Self, t: Ty| -> R<Vec<Local>> {
            let width = s.layouts.width(t)?;
            Ok(s.word_locals(width))
        };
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
                cloned,
            } => {
                let is_over = Expr::bin(Bin::Eq, Expr::Get(*at), last.clone());
                self.out.push(Stmt::If(is_over, end.stmts(), Vec::new()));
                let place = Place::at(Expr::Get(*at));
                let words = match cloned {
                    true => self.clone_of(ty, place)?,
                    false => self.read(place, ty)?,
                };
                self.put(out, words);
                self.set(*at, add(Expr::Get(*at), *step));
                Ok(())
            }
            Lazy::Places {
                at,
                end: last,
                step,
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
                let is_over = Expr::bin(Bin::Eq, Expr::Get(*at), last.clone());
                let mut again = vec![Stmt::Set(*at, add(list.clone(), 8))];
                let is_empty = Expr::bin(Bin::Eq, Expr::Get(*at), last.clone());
                again.push(Stmt::If(is_empty, end.stmts(), Vec::new()));
                self.out.push(Stmt::If(is_over, again, Vec::new()));
                let words = self.clone_of(ty, Place::at(Expr::Get(*at)))?;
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
                let place = Place::Words(out.iter().map(|l| Expr::Get(*l)).collect());
                let word = self.borrowed(place, ty)?;
                let mut next = self.made_by(*f, vec![word], whole)?;
                self.hold_all(&mut next);
                self.write(state.clone(), next)
            }
            Lazy::Map { of, from, f } => {
                let words = self.made_of_next(of, *f, *from, ty, end)?;
                self.put(out, words);
                Ok(())
            }
            Lazy::Filter { of, f, ends } => {
                if *ends {
                    let (fits, yes, mut no) = self.asked(of, *f, ty, out, end)?;
                    no.extend(end.stmts());
                    self.out.push(Stmt::If(fits, yes, no));
                    return Ok(());
                }
                self.again(|s| {
                    let (fits, mut yes, no) = s.asked(of, *f, ty, out, &end.deeper())?;
                    yes.push(Stmt::Break(0));
                    s.out.push(Stmt::If(fits, yes, no));
                    Ok(())
                })
            }
            Lazy::FilterMap { of, from, f, ends } => {
                if *ends {
                    let words = self.made_of_next(of, *f, *from, option(ty), end)?;
                    return self.unpacked(words, ty, out, end);
                }
                self.again(|s| {
                    let words = s.made_of_next(of, *f, *from, option(ty), &end.deeper())?;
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
                let is_over = Expr::bin(Bin::Le, Expr::Get(*left), Expr::Const(0));
                self.out.push(Stmt::If(is_over, end.stmts(), Vec::new()));
                self.set(*left, add(Expr::Get(*left), -1));
                self.pull(of, ty, out, end)
            }
            Lazy::Skip { of, left } => {
                self.again(|s| {
                    let is_over = Expr::bin(Bin::Le, Expr::Get(*left), Expr::Const(0));
                    s.out
                        .push(Stmt::If(is_over, vec![Stmt::Break(0)], Vec::new()));
                    s.set(*left, add(Expr::Get(*left), -1));
                    s.pull(of, ty, out, &end.deeper())?;
                    s.drop_words(out, ty)
                })?;
                self.pull(of, ty, out, end)
            }
            Lazy::SkipWhile { of, f, is_over } => self.again(|s| {
                s.pull(of, ty, out, &end.deeper())?;
                s.out.push(Stmt::If(
                    Expr::Get(*is_over),
                    vec![Stmt::Break(0)],
                    Vec::new(),
                ));
                let skips = s.says(*f, out, ty)?;
                let yes = s.aside(|s| s.drop_words(out, ty))?;
                let no = vec![Stmt::Set(*is_over, Expr::Const(1)), Stmt::Break(0)];
                s.out.push(Stmt::If(skips, yes, no));
                Ok(())
            }),
            Lazy::StepBy { of, n, has_begun } => {
                let left = self.word_local();
                let between = Expr::bin(Bin::Mul, add(n.clone(), -1), Expr::Get(*has_begun));
                self.set(left, between);
                self.set(*has_begun, Expr::Const(1));
                let skip = Lazy::Skip {
                    of: of.clone(),
                    left,
                };
                self.pull(&skip, ty, out, end)
            }
            Lazy::Enumerate { of, i } => {
                let [_, inner] = ty.tuple_parts().unwrap_or(&[]) else {
                    return internal("no pair");
                };
                self.pull(of, *inner, &out[1..], end)?;
                self.set(out[0], Expr::Get(*i));
                self.set(*i, add(Expr::Get(*i), 1));
                Ok(())
            }
            Lazy::Inspect { of, f } => {
                if let Lazy::List { cloned: true, .. } = &**of {
                    let place = self.next_element(of, end)?;
                    let word = self.borrowed(place.clone(), ty)?;
                    self.made_by(*f, vec![word], Ty::Unit)?;
                    let words = self.clone_of(ty, place)?;
                    self.put(out, words);
                    return Ok(());
                }
                self.pull(of, ty, out, end)?;
                let place = Place::Words(out.iter().map(|l| Expr::Get(*l)).collect());
                let word = self.borrowed(place, ty)?;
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
            Lazy::Chain { a, b, is_second } => self.again(|s| {
                let first = s.aside(|s| {
                    let next = End {
                        first: vec![Stmt::Set(*is_second, Expr::Const(1))],
                        goes_on: true,
                        depth: 0,
                    };
                    s.pull(a, ty, out, &next)?;
                    s.out.push(Stmt::Break(0));
                    Ok(())
                })?;
                s.out
                    .push(Stmt::If(Expr::Get(*is_second), Vec::new(), first));
                s.pull(b, ty, out, &end.deeper())?;
                s.out.push(Stmt::Break(0));
                Ok(())
            }),
            Lazy::Scan { of, from, state, f } => {
                let value = locals_of(self, *from)?;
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
            Lazy::Flat {
                of,
                from,
                f,
                list,
                at,
                step,
            } => {
                let value = locals_of(self, *from)?;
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
                    s.pull(of, *from, &value, &end.deeper())?;
                    let mut words = match f {
                        Some(f) => s.made_of(*f, &value, *from, Ty::Vec(ty.leak()))?,
                        None => value.iter().map(|l| Expr::Get(*l)).collect(),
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
        self.all_of(&lazy, ty, each)?;
        self.chain_is_over(mark, &mut [])
    }

    /// Whoever asked for all values has the chain, whose variables start at `mark`: what it did
    /// not give goes before the result is used.
    fn chain_is_over(&mut self, mark: usize, result: &mut [Expr]) -> R<()> {
        match self.types.has_destructors() {
            true => self.leave_with(mark, result),
            false => Ok(()),
        }
    }

    fn all_of(
        &mut self,
        lazy: &Lazy,
        ty: Ty,
        each: impl FnOnce(&mut Self, &[Local], Ty) -> R<()>,
    ) -> R<()> {
        let width = self.layouts.width(ty)?;
        let out = self.word_locals(width);
        self.again(|s| {
            s.pull(lazy, ty, &out, &End::leave())?;
            each(s, &out, ty)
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

    /// How many values there are.
    pub(super) fn count_of(&mut self, n: &'a Node) -> R<Expr> {
        let count = self.zero();
        self.go_through(n, |s, value, ty| {
            s.drop_words(value, ty)?;
            s.set(count, add(Expr::Get(count), 1));
            Ok(())
        })?;
        Ok(Expr::Get(count))
    }

    /// A call of one of the functions of `iter` that give something else than a chain.
    pub(super) fn chain_ends(&mut self, n: &'a Node, function: &str) -> R<Vec<Expr>> {
        let ret = self.ty(n)?;
        match function {
            "to_vec" => return self.all_in_list(&n.kids[0]),
            "peek" | "next_if" => return self.peeked(n, function),
            "all_ok" | "all_some" => return self.all_good(n, function),
            _ => {}
        }
        let from = self.values_of(self.ty(&n.kids[0])?)?;
        let mark = self.vars.len();
        let lazy = self.open_from(&n.kids[0], function == "next")?;
        let width = self.layouts.width(ret)?;
        let result = self.word_locals(width);
        let words =
            |value: &[Local]| -> Vec<Expr> { value.iter().map(|l| Expr::Get(*l)).collect() };
        if function == "fold" {
            let start = self.value_of(&n.kids[1], ret)?;
            self.put(&result, start);
            let f = self.function_in(&n.kids[2])?;
            let lent = self.only_looks(n, 2);
            self.all_of(&lazy, from, |s, value, ty| {
                let mut args = words(&result);
                match lent {
                    true => args.push(s.borrowed(Place::Words(words(value)), ty)?),
                    false => args.extend(words(value)),
                }
                let mut made = s.made_by(f, args, ret)?;
                s.hold_all(&mut made);
                if lent {
                    s.drop_words(value, ty)?;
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
        self.all_of(&lazy, from, |s, value, ty| {
            let Some(arg) = arg else {
                let stmts = found(s, words(value))?;
                s.out.extend(stmts);
                return Ok(());
            };
            match function {
                "get" => {
                    let is_it = is_zero(Expr::Get(arg));
                    let yes = found(s, words(value))?;
                    let mut no = s.aside(|s| s.drop_words(value, ty))?;
                    no.push(Stmt::Set(arg, add(Expr::Get(arg), -1)));
                    s.out.push(Stmt::If(is_it, yes, no));
                }
                "find" => {
                    let is_it = s.says(arg, value, ty)?;
                    let yes = found(s, words(value))?;
                    let no = s.aside(|s| s.drop_words(value, ty))?;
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
            None => self.open(&s.kids[0])?,
        };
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
            l.pull(&lazy, ty, &out, &End::leave())?;
            let mark = l.vars.len();
            if let Some((name, i)) = i {
                let mut now = Expr::Get(i);
                l.hold(&mut now);
                l.set(i, add(Expr::Get(i), 1));
                l.vars
                    .push(Var::plain(name, Ty::I64, Place::Words(vec![now])));
            }
            let values = out.iter().map(|o| Expr::Get(*o)).collect();
            l.declare_given(second, ty, values)?;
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
            let at = self.in_block(values, ty)?;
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
        self.vars.push(Var {
            owners: vec![0],
            is_rest: true,
            ..Var::plain("", ty, Place::Words(vec![list, Expr::Get(at)]))
        });
        Ok(Lazy::List {
            at,
            end,
            step,
            cloned: false,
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
