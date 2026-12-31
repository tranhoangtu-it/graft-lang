//! Calls of functions, and of what the compiler knows by name.

use super::exprs::Spot;
use super::flow::can_leave;
use super::types::{fit, ROUNDED};
use super::values::Place;
use super::{internal, Lowerer, R};
use crate::asm::Rt;
use crate::ast::{Kind, Node};
use crate::check;
use crate::defs::{last_part, LIBRARY, RESERVED_PREFIX};
use crate::instance::Instance;
use crate::ir::{Bin, Callee, Expr, Stmt, Un};
use crate::link::foreign_symbol;
use crate::traits::KEPT;
use crate::types::{Ty, BIG, BUILTIN_TYPES, I128, LEN, ORDERING, U128, U64};

/// The arguments of a call.
pub(super) struct Args {
    words: Vec<Expr>,
    /// Variables kept in locals that the function changes: it gets the address of a
    /// block of the frame, and the words are read back from there afterwards.
    back: Vec<(Place, Place)>,
}

/// Whether a function is part of the library.
fn is_library(name: &str) -> bool {
    name.starts_with(RESERVED_PREFIX) || name.split("::").next() == Some(LIBRARY)
}

impl<'a> Lowerer<'a> {
    pub(super) fn call(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        let Some((name, types)) = self.target(n) else {
            return self.call_value(n);
        };
        if self.types.variant(name).is_some() {
            return self.variant(n, name, types);
        }
        if let (check::MADE_FROM, [to]) = (name, types) {
            return self.made_from(n, *to);
        }
        if self.sigs.function(name).is_none() {
            return self.special(n, last_part(name));
        }
        // `write!(out, ..)` is a call of a function: what its text is made of stays until the
        // statement is over.
        const WRITES: [&str; 4] = [
            "write_text",
            "write_line",
            "write_formatted",
            "write_formatted_line",
        ];
        if self.types.has_destructors() && WRITES.contains(&last_part(name)) {
            self.handed_on = n.kids.get(1);
        }
        if let Some(function) = name.strip_prefix("std::iter::") {
            if check::chained(self.ty(n)?).is_some() {
                return internal("a chain as a value");
            }
            return self.with_zips(n, false, |s| s.chain_ends(n, function));
        }
        if let Some(of) = types.first().filter(|_| !self.generics.is_empty()) {
            if let Some(values) = self.own_total(n, name, *of)? {
                return Ok(values);
            }
        }
        if let Some(values) = self.in_order(n)? {
            return Ok(values);
        }
        // A list that was made on the spot is nobody else's. One that a lock or a `RefCell`
        // lends still belongs to it.
        let made = n.kids.first().filter(|_| name == "std::vec::to_vec");
        let is_lent = |k: &Node| k.ty.behind().is_some() || self.gives_place(k);
        if let Some(list) = made.filter(|k| k.kind == Kind::Call && !is_lent(k)) {
            let ty = self.ty(list)?;
            if ty == self.ty(n)? {
                return self.value_of(list, ty);
            }
        }
        if let Some((n, name, types)) = self.short_way(n, name) {
            let (callee, args, ret) = self.prepared(n, name, types)?;
            return self.invoke(callee, args, ret);
        }
        let (callee, args, ret) = self.prepared(n, name, types)?;
        let given = self.invoke(callee, args, ret)?;
        self.flow.stopped |= self.sigs.function(name).is_some_and(|f| f.never);
        Ok(given)
    }

    /// `m.keys().first()` needs no list of all keys: the function for both calls in one, with
    /// the inner one, whose arguments it takes.
    fn short_way(
        &self,
        n: &'a Node,
        outer: &str,
    ) -> Option<(&'a Node, &'static str, &'static [Ty])> {
        let is_first = match outer {
            "std::vec::first" => true,
            "std::vec::last" => false,
            _ => return None,
        };
        let inner = n.kids.first().filter(|k| k.kind == Kind::Call)?;
        let (name, types) = self.target(inner)?;
        let both = match (name, is_first) {
            ("std::map::keys", true) => "__map_first_key",
            ("std::map::values", true) => "__map_first_value",
            ("std::BTreeMap::keys", true) => "__btree_first_key",
            ("std::BTreeMap::keys", false) => "__btree_last_key",
            ("std::BTreeMap::values", true) => "__btree_first_value",
            ("std::BTreeMap::values", false) => "__btree_last_value",
            ("std::BTreeMap::range_from", true) => "__btree_first_from",
            ("std::BTreeMap::range_before", false) => "__btree_last_before",
            ("std::BTreeMap::range_up_to", false) => "__btree_last_up_to",
            ("std::BTreeSet::range_from", true) => "__btree_set_first_from",
            ("std::BTreeSet::range_before", false) => "__btree_set_last_before",
            ("std::BTreeSet::range_up_to", false) => "__btree_set_last_up_to",
            _ => return None,
        };
        Some((inner, both, types))
    }

    /// `a + b` for a type of the program that has a function for it.
    pub(super) fn own_operator(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        let Some((name, types)) = self.target(n) else {
            return internal("an operator without a function");
        };
        let (callee, args, ret) = self.prepared(n, name, types)?;
        self.invoke(callee, args, ret)
    }

    /// A call through a variable that holds a function.
    fn call_value(&mut self, n: &'a Node) -> R<Vec<Expr>> {
        let Some(spot) = self.variable(&n.val)? else {
            return internal(format!("`{}` was not looked up", n.val));
        };
        let once = spot.ty.called_once();
        let Ty::Fn(params, ret) = once.unwrap_or(spot.ty) else {
            return internal(format!("`{}` is no function", n.val));
        };
        // The variable is read first, whatever the arguments do to it.
        let word = match once {
            Some(_) => self.take(spot)?.swap_remove(0),
            None => spot.place.word(0),
        };
        let mut function = [self.steady(word)];
        let args = self.after(&mut function, |s| s.arguments(n, params, false))?;
        let [Expr::Get(local)] = function else {
            return internal("a function in no local");
        };
        let mut result = self.invoke(Callee::Local(local), args, *ret)?;
        if once.is_some() {
            self.hold_all(&mut result);
            self.done_once(Expr::Get(local));
        }
        Ok(result)
    }

    /// The function of this name that the program has for the type. In a function of the
    /// library the names are those of the library, but the types are those of the program.
    pub(super) fn own(&self, of: &'static str, function: &str) -> Option<&'static str> {
        // The errors of the library have functions of their own.
        let full = match crate::types::is_error(of) && BUILTIN_TYPES.contains(&of) {
            true => format!("{LIBRARY}::{of}::{function}"),
            false => self.types.own_name(Ty::Named(of, &[]), function)?,
        };
        let is_there = self.types.function(&full).is_some();
        is_there.then(|| crate::types::intern(&full))
    }

    /// The symbol of a function, noted as needed when nothing else brings it in.
    pub(super) fn symbol_of(&mut self, name: &'static str, types: &'static [Ty]) -> String {
        let (name, types) = self.meant(name, types);
        if types.is_empty() && !is_library(name) {
            return name.to_string();
        }
        self.need(Instance::Fn(name, types))
    }

    pub(super) fn prepared(
        &mut self,
        n: &'a Node,
        name: &'static str,
        types: &'static [Ty],
    ) -> R<(Callee, Args, Ty)> {
        let sigs = self.sigs;
        let Some(sig) = sigs.function(name) else {
            return internal(format!("no signature of `{name}`"));
        };
        let params: Vec<Ty> = sig
            .params
            .iter()
            .map(|p| self.types.filled(*p, &sig.generics, types))
            .collect();
        let ret = self.types.filled(sig.ret, &sig.generics, types);
        let symbol = self.symbol_of(name, types);
        let mut args = self.arguments(n, &params, check::takes_limit(name))?;
        if sig.wants_place {
            args.words.extend(self.blame(n));
        }
        Ok((Callee::Fn(symbol), args, ret))
    }

    /// `has_limit` is whether a number among them says how far the function goes at most.
    fn arguments(&mut self, n: &'a Node, params: &[Ty], has_limit: bool) -> R<Args> {
        let mut args = Args {
            words: Vec::new(),
            back: Vec::new(),
        };
        let mut guards = Vec::new();
        for (i, (a, param)) in n.kids.iter().zip(params).enumerate() {
            let leaves = n.kids[i + 1..].iter().any(can_leave);
            let back = &mut args.back;
            let guards = &mut guards;
            let more = self.after(&mut args.words, |s| {
                let mut words = s.argument(a, *param, leaves, back, guards)?;
                if has_limit && *param == Ty::I64 {
                    words = vec![s.limit(a, words.swap_remove(0))?];
                }
                Ok(words)
            })?;
            args.words.extend(more);
        }
        self.release(&guards)?;
        Ok(args)
    }

    /// The limit `word` that `a` is, as an `i64`: one that only a `u64` has room for, such as
    /// `usize::MAX`, is more than there can be of anything.
    pub(super) fn limit(&mut self, a: &'a Node, word: Expr) -> R<Expr> {
        // With room for a sum of it and a length.
        const MOST: i64 = 1 << 62;
        if self.ty(a)? != U64 {
            return Ok(word);
        }
        if let Expr::Const(count) = word {
            return Ok(Expr::Const(if count < 0 { MOST } else { count }));
        }
        let at = self.word_local();
        self.set(at, word);
        let is_beyond = Expr::bin(Bin::Lt, Expr::Get(at), Expr::Const(0));
        let most = vec![Stmt::Set(at, Expr::Const(MOST))];
        self.out.push(Stmt::If(is_beyond, most, Vec::new()));
        Ok(Expr::Get(at))
    }

    fn argument(
        &mut self,
        a: &'a Node,
        param: Ty,
        leaves: bool,
        back: &mut Vec<(Place, Place)>,
        guards: &mut Vec<usize>,
    ) -> R<Vec<Expr>> {
        match param {
            Ty::Ref(t, false) => Ok(vec![self.lend(a, *t)?]),
            Ty::Slice(..) if self.is_chain(a)? => Ok(vec![self.collected(a)?]),
            Ty::Slice(..) => {
                let spot = self.spot(a)?;
                Ok(vec![self.as_list(spot)?])
            }
            Ty::Ref(t, true) => {
                let spot = self.spot(a)?;
                // One of a known type that becomes a `dyn` for the call.
                let is_new = matches!(*t, Ty::Dyn(..)) && spot.ty != *t;
                let ty = if is_new { spot.ty } else { *t };
                let width = self.layouts.width(ty)?;
                let address = match spot.place {
                    Place::Words(mut words) => {
                        // A value made on the spot may still be constants, which cannot be
                        // read back into.
                        for word in &mut words {
                            if !matches!(word, Expr::Get(_)) {
                                self.hold(word);
                            }
                        }
                        let block = self.local(width.max(1), false);
                        let there = Place::at(Expr::Addr(block, 0));
                        self.write(there.clone(), words.clone())?;
                        back.push((Place::Words(words), there.clone()));
                        there.address()?
                    }
                    place => place.address()?,
                };
                Ok(vec![match is_new {
                    true => self.object_lent(Place::at(address), ty, *t)?.address()?,
                    false => address,
                }])
            }
            // `run(&mut step)`: a lambda is the address of its block in any case.
            Ty::Fn(..) if a.kind == Kind::Ref => self.value_of(&a.kids[0], param),
            _ => {
                let mut values = self.value_of(a, param)?;
                if leaves {
                    self.guard(&mut values, param, guards)?;
                }
                Ok(values)
            }
        }
    }

    /// The word of the list that a collection is where a list is looked at.
    pub(super) fn as_list(&mut self, spot: Spot) -> R<Expr> {
        let Some(item) = spot.ty.items() else {
            return Ok(spot.place.word(0));
        };
        let (function, types, words) = match spot.ty {
            Ty::Named("deque", types) => (
                "std::deque::to_vec",
                types,
                vec![self.borrowed(spot.place, spot.ty)?],
            ),
            Ty::Named("map", types) => (
                "std::map::entries",
                types,
                vec![self.borrowed(spot.place, spot.ty)?],
            ),
            Ty::Named("BTreeMap", types) => (
                "std::BTreeMap::entries",
                types,
                vec![self.borrowed(spot.place, spot.ty)?],
            ),
            Ty::Named("BTreeSet", types) => (
                "std::BTreeSet::to_vec",
                types,
                vec![self.borrowed(spot.place, spot.ty)?],
            ),
            Ty::Named("BinaryHeap", types) => (
                "std::BinaryHeap::to_vec",
                types,
                vec![self.borrowed(spot.place, spot.ty)?],
            ),
            Ty::Named("receiver", types) => {
                ("std::receiver::to_vec", types, vec![spot.place.word(0)])
            }
            Ty::Named("range", types) => {
                let words = self.read(spot.place, spot.ty)?;
                ("std::range::to_vec", types, words)
            }
            // The first word of a set and of a heap is the list of what is in it.
            _ => return Ok(spot.place.word(0)),
        };
        let list = self.library(function, types, words);
        Ok(self.kept(vec![list], Ty::Vec(item.leak()))?.place.word(0))
    }

    pub(super) fn invoke(&mut self, callee: Callee, args: Args, ret: Ty) -> R<Vec<Expr>> {
        let mut result = self.result_of(callee, args.words, ret)?;
        if !args.back.is_empty() {
            self.hold_all(&mut result);
            for (words, block) in args.back {
                let Place::Words(all) = &words else {
                    return internal("nothing to read back into");
                };
                let values = block.words(all.len());
                self.write(words, values)?;
            }
        }
        Ok(result)
    }

    /// The words a call returns.
    pub(super) fn result_of(
        &mut self,
        callee: Callee,
        mut args: Vec<Expr>,
        ret: Ty,
    ) -> R<Vec<Expr>> {
        let width = self.layouts.width(ret)?;
        match width {
            0 => {
                self.out.push(Stmt::Do(Expr::Call(callee, args)));
                Ok(Vec::new())
            }
            1 => Ok(vec![Expr::Call(callee, args)]),
            _ => {
                let block = self.local(width, true);
                args.push(Expr::Addr(block, 0));
                self.out.push(Stmt::Do(Expr::Call(callee, args)));
                Ok(Place::at(Expr::Addr(block, 0)).words(width))
            }
        }
    }

    /// `return f(..);` in `f` itself, which needs no new frame when nothing of this
    /// one is needed any more. False when it is anything else.
    pub(super) fn return_own_call(&mut self, e: &'a Node) -> R<bool> {
        let Some((name, types)) = self.target(e).filter(|_| e.kind == Kind::Call) else {
            return Ok(false);
        };
        if self.sigs.function(name).is_none() || Instance::Fn(name, types).symbol() != self.symbol {
            return Ok(false);
        }
        let sigs = self.sigs;
        let borrows = sigs.function(name).is_some_and(|sig| {
            let lent = |p: &Ty| matches!(p, Ty::Ref(..) | Ty::Slice(..));
            let mut params = sig.params.iter().zip(&e.kids);
            params.any(|(p, a)| lent(p) && !self.outlives(a))
        });
        let (callee, mut args, ret) = self.prepared(e, name, types)?;
        // What a function `drop` does shows whether it runs before the call or after it.
        let types = self.types;
        let shows = |v: usize| types.shows_end(self.vars[v].ty) && self.is_full(v);
        let stays = !args.back.is_empty()
            || (borrows && self.frees(0))
            || (0..self.vars.len()).any(shows)
            || args.words.iter().any(|w| self.in_frame(w));
        if stays {
            let mut values = self.invoke(callee, args, ret)?;
            self.after(&mut values, |s| s.free_down_to(0))?;
            self.hold_all(&mut values);
            self.give(values)?;
        } else {
            self.after(&mut args.words, |s| s.free_down_to(0))?;
            args.words.extend(self.ret_at.map(Expr::Get));
            let call = Expr::Call(callee, args.words);
            self.out.push(Stmt::Return(Some(call)));
        }
        self.flow.stopped = true;
        Ok(true)
    }

    /// Whether an argument is, or is part of, what this function was lent itself, so that
    /// it stays when everything the function owns is freed.
    fn outlives(&self, a: &Node) -> bool {
        match a.kind {
            Kind::Ref => self.outlives(&a.kids[0]),
            Kind::Var => {
                let root = a.val.split('.').next().unwrap_or(&a.val);
                self.find(root).is_some_and(|v| self.vars[v].is_lent)
            }
            _ => false,
        }
    }

    // ---- what the compiler knows by name ------------------------------------

    /// What `println!(..)`, `format!(..)` and `assert!(..)` make to look at is gone when they are
    /// done: these macros of Rust have a statement of their own inside.
    pub(super) fn special(&mut self, n: &'a Node, name: &str) -> R<Vec<Expr>> {
        let is_macro = matches!(
            name,
            "print" | "eprint" | "print_text" | "format" | "assert" | "assert_eq"
        );
        let is_handed_on = self.handed_on.take().is_some_and(|t| std::ptr::eq(t, n));
        if !is_macro || is_handed_on || !self.types.has_destructors() {
            return self.known_by_name(n, name);
        }
        let mark = self.vars.len();
        let mut values = self.known_by_name(n, name)?;
        self.leave_with(mark, &mut values)?;
        Ok(values)
    }

    fn known_by_name(&mut self, n: &'a Node, name: &str) -> R<Vec<Expr>> {
        let first = n.kids.first();
        let arg = || first.ok_or_else(|| format!("internal error: `{name}` of nothing"));
        match name {
            "print" => self.print(n)?,
            "eprint" => {
                let (text, owned) = self.message(n, 0, "\n")?;
                self.say("__write_error", text, owned);
            }
            "print_text" => {
                self.handed_on = first;
                let text = self.lend(arg()?, Ty::String)?;
                let call = self.runtime("__print_text", vec![text]);
                self.out.push(Stmt::Do(call));
            }
            "format" => return Ok(vec![self.formatted(n)?]),
            "to_string" => return Ok(vec![self.string_of(arg()?)?]),
            "panic" => self.panic(n, 0)?,
            "exit" => {
                let code = self.word(arg()?)?;
                let call = self.runtime("__quit", vec![code]);
                self.out.push(Stmt::Do(call));
                self.flow.stopped = true;
            }
            "assert" => self.assert(n)?,
            "assert_eq" => self.assert_eq(n)?,
            check::SAME | check::LOOKED_AT => {
                let value = arg()?;
                return self.value_of(value, self.ty(value)?);
            }
            "len" => return Ok(vec![self.length(n)?]),
            "clone" => {
                let spot = self.spot(arg()?)?;
                // Another word for a place that was lent.
                if let ty @ Ty::Ref(..) = self.ty(n)? {
                    if !matches!(spot.ty, Ty::Ref(..)) {
                        return Ok(vec![self.word_of(spot.place, ty)?]);
                    }
                }
                return self.told_copy(spot.ty, spot.place);
            }
            _ if check::number_type(name).is_some() => {
                let Some(to) = check::number_type(name) else {
                    return internal(format!("`{name}` makes no number"));
                };
                let arg = arg()?;
                let from = self.seen(arg)?;
                // `let x: u128 = 0xffff_ffff_ffff_ffff;`
                let to = Some(self.ty(n)?).filter(|t| t.is_wide()).unwrap_or(to);
                if let Some(words) = self.wide_conversion(n, from, to)? {
                    return Ok(words);
                }
                let (wide, to) = match to.is_wide() {
                    true => (Some(from), Ty::I64),
                    false => (None, to),
                };
                let value = self.lend(arg, from)?;
                if matches!(from, Ty::String | BIG) {
                    let read = match (name, from) {
                        ("to_f64", BIG) => "__big_to_f64",
                        (_, BIG) => "__big_to_i64",
                        ("to_f64" | "to_f32", _) => "__float_in",
                        _ => "__number_in",
                    };
                    let mut words = vec![value];
                    if read != "__big_to_f64" {
                        words.extend(self.blame(n));
                    }
                    let number = self.runtime(read, words);
                    let number = match (to, from) {
                        // Whole numbers come from there.
                        (Ty::F32, BIG) => Expr::Un(Un::ToFloat, Box::new(number)),
                        _ => number,
                    };
                    return Ok(vec![match to {
                        Ty::F32 => self.runtime(ROUNDED, vec![number]),
                        _ => fit(to, number),
                    }]);
                }
                let (value, from) = match from {
                    Ty::F32 => (value, Ty::F64),
                    // `Less` is -1.
                    ORDERING => (super::add(value, -1), Ty::I64),
                    Ty::Named(name, types) => match self.own(name, crate::parser::NUMBER) {
                        Some(function) => {
                            let symbol = self.symbol_of(function, types);
                            (Expr::call(&symbol, vec![value]), Ty::I64)
                        }
                        None => (value, Ty::I64),
                    },
                    from => (value, from),
                };
                let word = match (to, from) {
                    (Ty::F32, Ty::F64) => self.rounded(value),
                    (Ty::F32, _) => {
                        let number = match from {
                            U64 => self.runtime("__large_to_f64", vec![value]),
                            _ => Expr::Un(Un::ToFloat, Box::new(value)),
                        };
                        self.rounded(number)
                    }
                    (Ty::F64, U64) => self.runtime("__large_to_f64", vec![value]),
                    (Ty::F64, _) if from.is_whole() => Expr::Un(Un::ToFloat, Box::new(value)),
                    (Ty::I64 | LEN, Ty::F64) => self.whole_part(value),
                    (U64, Ty::F64) => self.runtime("__f64_to_large", vec![value]),
                    (Ty::Int(kind), Ty::F64) => {
                        let greatest = (1i64 << (kind.bits() - u32::from(kind.is_signed()))) - 1;
                        let least = if kind.is_signed() { -greatest - 1 } else { 0 };
                        let ends = [least, greatest].map(Expr::Const);
                        let words = std::iter::once(value).chain(ends).collect();
                        self.runtime("__f64_to_short", words)
                    }
                    // A sum of two of the kind can be beyond it, too.
                    _ => fit(to, value),
                };
                return Ok(match wide {
                    Some(from) => self.wide_of_word(from, word),
                    None => vec![word],
                });
            }
            _ => return self.raw(n, name),
        }
        Ok(Vec::new())
    }

    /// The part before the point of a number. The processor gives the least `i64` for what
    /// has none that fits, where the nearest one is meant, and 0 for what is no number.
    fn whole_part(&mut self, value: Expr) -> Expr {
        let value = self.steady(value);
        let at = self.word_local();
        self.set(at, Expr::Un(Un::ToInt, Box::new(value.clone())));
        // Inside of the library the function that puts this right would call itself.
        if self.sigs.runtime {
            return Expr::Get(at);
        }
        let nearest = self.runtime("__f64_beyond", vec![value]);
        let is_none = Expr::bin(Bin::Eq, Expr::Get(at), Expr::Const(i64::MIN));
        self.out
            .push(Stmt::If(is_none, vec![Stmt::Set(at, nearest)], Vec::new()));
        Expr::Get(at)
    }

    fn length(&mut self, n: &'a Node) -> R<Expr> {
        let Some(mut a) = n.kids.first() else {
            return internal("the length of nothing");
        };
        // Rust knows it without calling the functions of a chain, and `count` calls them.
        if n.val == ".len" && !self.sigs.runtime {
            a = check::counted(a);
            if check::is_measured(a, self.sigs) {
                let mark = self.vars.len();
                let lazy = self.with_zips(a, false, |s| s.open(a))?;
                let mut size = [self.known_size(&lazy)?];
                self.chain_is_over(mark, &mut size)?;
                let [size] = size;
                return Ok(size);
            }
        }
        let is_told = !self.sigs.runtime && check::come_in_turn(a, self.sigs);
        if self.is_chain(a)? || is_told || self.ends_one_by_one(a) {
            return self.with_zips(a, false, |s| s.count_of(a));
        }
        let spot = self.spot(a)?;
        if let Ty::Arr(_, len) = spot.ty {
            return Ok(Expr::Const(i64::from(len)));
        }
        match spot.ty {
            Ty::Named("range", _) => Ok(self.steady_place(spot.place).word(2)),
            Ty::Named("deque", _) => {
                let place = self.steady_place(spot.place);
                let both = [place.word(0).len(), place.word(1).len()];
                let [front, back] = both;
                Ok(Expr::bin(Bin::Add, front, back))
            }
            Ty::Named("BTreeMap", _) => Ok(self.steady_place(spot.place).word(2)),
            Ty::Named("BTreeSet", _) => Ok(self.steady_place(spot.place).word(1)),
            // The first word of a map or a set is its list of keys.
            _ => Ok(spot.place.word(0).len()),
        }
    }

    /// Whether a function of the program says what a value of this type, or a part of it,
    /// starts as.
    pub(super) fn has_own_start(&self, ty: Ty) -> R<bool> {
        if self.types.own_start(ty).is_some() {
            return Ok(true);
        }
        let Ty::Named(name, _) = ty else {
            return Ok(false);
        };
        if BUILTIN_TYPES.contains(&name) {
            return Ok(false);
        }
        let shape = self.layouts.shape(ty)?;
        if shape.is_enum {
            return Ok(false);
        }
        for part in shape.members.iter().flatten() {
            if self.has_own_start(part.ty)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The words of a value to start from: 0, something empty, or what `Name::default()` gives.
    pub(super) fn start_value(&mut self, ty: Ty) -> R<Vec<Expr>> {
        if let (Some(function), Ty::Named(_, types)) = (self.types.own_start(ty), ty) {
            let callee = Callee::Fn(self.symbol_of(function, types));
            return self.result_of(callee, Vec::new(), ty);
        }
        let mut words = vec![Expr::Const(0); self.layouts.width(ty)?];
        if self.has_own_start(ty)? {
            let shape = self.layouts.shape(ty)?;
            for part in shape.members.iter().flatten() {
                let mut own = self.start_value(part.ty)?;
                self.hold_all(&mut own);
                words.splice(part.at..part.at + part.width, own);
            }
            return Ok(words);
        }
        if !matches!(ty, Ty::Named("option", _)) {
            for owner in self.layouts.owners(ty)? {
                words[owner] = Expr::Text(String::new());
            }
        }
        Ok(words)
    }

    /// The raw operations the library is made of.
    fn raw(&mut self, n: &'a Node, name: &str) -> R<Vec<Expr>> {
        if name == "__foreign" {
            return match n.kids.as_slice() {
                [library, name] if [library, name].iter().all(|k| k.kind == Kind::Str) => {
                    let symbol = foreign_symbol(&library.val, &name.val);
                    Ok(vec![Expr::Table(symbol).load(0)])
                }
                _ => internal("the name of a foreign function is a literal"),
            };
        }
        if check::raw_op(name).is_some() {
            let mut words = Vec::with_capacity(n.kids.len());
            for k in &n.kids {
                let more = self.after(&mut words, |s| s.word(k))?;
                words.push(more);
            }
            return self.raw_words(name, words);
        }
        if name == "__unset" {
            let ty = self.ty(n)?;
            return Ok(vec![Expr::Const(0); self.layouts.width(ty)?]);
        }
        if name == "__start" {
            let ty = self.ty(n)?;
            return self.start_value(ty);
        }
        let Some(a) = n.kids.first() else {
            return internal(format!("`{name}` of nothing"));
        };
        match name {
            "__word" => Ok(vec![self.spot(a)?.place.word(0)]),
            "__at" => {
                let spot = self.spot(a)?;
                Ok(vec![spot.place.address()?])
            }
            "__stride" => {
                let elem = self.ty(a)?.element().unwrap_or(Ty::I64);
                Ok(vec![Expr::Const(8 * self.layouts.stride(elem)? as i64)])
            }
            "__type_id" => {
                let elem = self.ty(a)?.element().unwrap_or(Ty::I64);
                Ok(vec![Expr::Const(super::objects::number_of(elem))])
            }
            "__owns" => {
                let ty = self.ty(a)?;
                let ty = ty.element().unwrap_or(ty);
                Ok(vec![Expr::Const(i64::from(self.layouts.is_owned(ty)))])
            }
            "__hash" => {
                let ty = self.ty(a)?.target();
                let word = self.lend(a, ty)?;
                Ok(vec![self.hash(ty, word)?])
            }
            "__order" => {
                let ty = self.ty(a)?.target();
                let mut left = [self.lend(a, ty)?];
                let right = self.after(&mut left, |s| s.lend(&n.kids[1], ty))?;
                let [left] = left;
                Ok(vec![self.order(ty, left, right)?])
            }
            "__plus" | "__times" => {
                let ty = self.ty(a)?;
                let mut left = [self.lend(a, ty)?];
                let right = self.after(&mut left, |s| s.lend(&n.kids[1], ty))?;
                let [left] = left;
                let op = if name == "__plus" { "+" } else { "*" };
                if ty == BIG {
                    return Ok(vec![self.big_operation(op, left, right, n)?]);
                }
                if ty.is_wide() {
                    let both = [left, right].map(|at| self.steady(at));
                    let [left, right] = both.map(|at| Place::at(at).words(2));
                    return self.wide_operation(op, (ty, left), (ty, right), n);
                }
                Ok(vec![self.operation(op, ty, left, right, 0)?])
            }
            "__before" => {
                let answer = self.word(a)?;
                Ok(vec![match self.ty(a)? {
                    ORDERING => Expr::bin(Bin::Eq, answer, Expr::Const(0)),
                    _ => answer,
                }])
            }
            "__after" => {
                let answer = self.word(a)?;
                Ok(vec![match self.ty(a)? {
                    ORDERING => Expr::bin(Bin::Eq, answer, Expr::Const(2)),
                    _ => answer,
                }])
            }
            "__gives_order" => {
                let gives = matches!(self.ty(a)?, Ty::Fn(_, ret) if *ret == ORDERING);
                Ok(vec![Expr::Const(i64::from(gives))])
            }
            "__parsed" => {
                let text = self.lend(a, Ty::String)?;
                let ty = self.ty(n)?;
                let read = match ty {
                    Ty::Named(_, [Ty::F64, _]) => "std::string::try_f64",
                    Ty::Named(_, [Ty::F32, _]) => "std::string::try_f32",
                    Ty::Named(_, [Ty::Bool, _]) => "std::string::try_bool",
                    Ty::Named(_, [Ty::Char, _]) => "std::string::try_char",
                    Ty::Named(_, [Ty::String, _]) => "std::string::try_string",
                    Ty::Named(_, [Ty::Int(kind), _]) => {
                        crate::types::intern(&format!("std::{}::parsed", kind.module()))
                    }
                    Ty::Named(_, [U128, _]) => "std::u128::parsed",
                    Ty::Named(_, [I128, _]) => "std::i128::parsed",
                    Ty::Named(_, [Ty::Named(name, _), _]) => {
                        crate::types::intern(&format!("{name}::from_str"))
                    }
                    _ => "std::string::try_i64",
                };
                let symbol = self.symbol_of(read, &[]);
                self.result_of(Callee::Fn(symbol), vec![text], ty)
            }
            "__tried" => {
                let (from, ty) = (self.seen(a)?, self.ty(n)?);
                if let Ty::Named(_, [to, _]) = ty {
                    if from.is_wide() || to.is_wide() {
                        return self.wide_tried(a, from, *to, ty);
                    }
                }
                let function = match ty {
                    Ty::Named(_, [Ty::Named(name, _), _]) => format!("{name}::try_from"),
                    Ty::Named(_, [Ty::Int(kind), _]) => format!("std::{}::try_from", kind.module()),
                    Ty::Named(_, [to, _]) => format!("std::{}::try_from", to.name()),
                    _ => return internal("no type to try"),
                };
                let mut value = self.value_of(a, from)?;
                if let (Ty::Char, Ty::Named(_, [to, _])) = (from, ty) {
                    if to.is_whole() {
                        let greatest = match to {
                            Ty::Int(kind) if kind.bits() < 32 => {
                                (1 << (kind.bits() - u32::from(kind.is_signed()))) - 1
                            }
                            _ => i64::MAX,
                        };
                        value.push(Expr::Const(greatest));
                        let types = std::slice::from_ref(to);
                        let symbol = self.symbol_of("__tried_char", types);
                        return self.result_of(Callee::Fn(symbol), value, ty);
                    }
                }
                // What is beyond an `i64` fits none of the smaller ones either.
                let function = match (from, ty) {
                    (U64, Ty::Named(_, [Ty::I64, _])) => "__u64_as_i64".to_string(),
                    (U64, Ty::Named(_, [U64, _])) => "__u64_itself".to_string(),
                    (U64, Ty::Named(_, [to @ Ty::Int(_), _])) if *to != U64 => {
                        value = vec![self.runtime("__u64_or_most", value)];
                        function
                    }
                    _ => function,
                };
                let symbol = self.symbol_of(crate::types::intern(&function), &[]);
                self.result_of(Callee::Fn(symbol), value, ty)
            }
            "__kept" => {
                let ty = self.ty(a)?;
                // Of what has one owner there is no copy, so that one is not asked for later.
                if self.types.without_copy(ty).is_some() {
                    return self.object(vec![Expr::Const(0)], Ty::Bool, KEPT);
                }
                let place = self.spot(a)?.place;
                let copy = self.clone_of(ty, place)?;
                self.object(copy, ty, KEPT)
            }
            "__table_of" => match self.ty(a)?.target() {
                Ty::Named("option", [of]) => Ok(vec![self.object_table(*of, KEPT)]),
                ty => internal(format!("no type to ask for in `{}`", ty.name())),
            },
            "__source" => {
                let (ty, whole) = (self.ty(a)?, self.ty(n)?);
                let source = match ty {
                    Ty::Named(name, _) => self.own(name, "source"),
                    _ => None,
                };
                let Some(function) = source else {
                    return Ok(vec![Expr::Const(0); self.layouts.width(whole)?]);
                };
                let value = self.lend(a, ty)?;
                let symbol = self.symbol_of(function, &[]);
                self.result_of(Callee::Fn(symbol), vec![value], whole)
            }
            "__fit" => {
                let number = self.word(a)?;
                Ok(vec![fit(self.ty(n)?, number)])
            }
            "__number" => {
                let number = self.word(a)?;
                let ty = self.ty(n)?;
                if ty.is_wide() {
                    return Ok(self.wide_of_word(Ty::I64, number));
                }
                Ok(vec![match ty {
                    // What a sum begins with: the one number that changes no other, as in Rust,
                    // so that the sum of nothing is `-0`.
                    Ty::F64 | Ty::F32 if matches!(number, Expr::Const(0)) => {
                        Expr::Const((-0.0f64).to_bits() as i64)
                    }
                    Ty::F64 | Ty::F32 => Expr::Un(Un::ToFloat, Box::new(number)),
                    BIG => self.runtime("__big_of", vec![number]),
                    _ => number,
                }])
            }
            "__show" | "__show_plain" => {
                let mut out = [self.word(a)?];
                let value = &n.kids[1];
                let ty = self.ty(value)?.target();
                let word = self.after(&mut out, |s| s.lend(value, ty))?;
                let [out] = out;
                Ok(vec![self.shown(out, ty, word, name == "__show")?])
            }
            "__feed" => {
                let mut out = [self.word(a)?];
                let value = &n.kids[1];
                let ty = self.ty(value)?.target();
                let word = self.after(&mut out, |s| s.lend(value, ty))?;
                let [out] = out;
                Ok(vec![self.fed(out, ty, word)?])
            }
            "__show_in_kind" => {
                let mut out = [self.word(a)?];
                let value = &n.kids[1];
                let ty = self.ty(value)?.target();
                let word = self.after(&mut out, |s| s.lend(value, ty))?;
                let mut both = [out[0].clone(), word];
                let digits = self.after(&mut both, |s| s.word(&n.kids[3]))?;
                let code = crate::ast::int_value(&n.kids[2].val).unwrap_or(0);
                let [out, word] = both;
                Ok(vec![self.shown_in_kind(out, ty, word, code, digits)?])
            }
            "__kind_shown" => {
                let ty = self.ty(a)?.target();
                Ok(vec![Expr::Const(Self::kind_shown(ty))])
            }
            "__to_json" => {
                let mut out = [self.word(a)?];
                let value = &n.kids[1];
                let ty = self.ty(value)?.target();
                let word = self.after(&mut out, |s| s.lend(value, ty))?;
                let [out] = out;
                Ok(vec![self.json_text(out, ty, word)?])
            }
            "__read_as" => {
                let value_ty = self.ty(a)?;
                let mut both = [self.lend(a, value_ty)?];
                let why = self.after(&mut both, |s| s.word(&n.kids[1]))?;
                let [value] = both;
                let Ty::Named("option", [wanted]) = self.ty(n)? else {
                    return internal("what is read from JSON is no option");
                };
                self.json_read(*wanted, value, why)
            }
            "__put_value" => {
                let mut at = [self.word(a)?];
                let ty = self.ty(&n.kids[1])?;
                let values = self.after(&mut at, |s| s.value_of(&n.kids[1], ty))?;
                let [at] = at;
                self.write(Place::at(at), values)?;
                Ok(Vec::new())
            }
            "__forget" => {
                let ty = self.ty(a)?;
                let values = self.value_of(a, ty)?;
                self.discard(values);
                Ok(Vec::new())
            }
            "__take_value" => {
                let at = self.word(a)?;
                let ty = self.ty(n)?;
                let mut values = self.read(Place::at(at), ty)?;
                // What is written there next does not change what was taken.
                self.hold_all(&mut values);
                Ok(values)
            }
            "__own" => Ok(vec![self.word(a)?]),
            "__drop_at" => {
                // The type is that of the elements of the list in the second place.
                let mut at = [self.word(a)?];
                let list = self.ty(&n.kids[1])?;
                self.after(&mut at, |s| {
                    let list = s.spot(&n.kids[1])?;
                    s.discard(vec![list.place.word(0)]);
                    Ok(())
                })?;
                let [at] = at;
                let elem = list.element().unwrap_or(list);
                let place = self.steady_place(Place::at(at));
                self.drop_value(&place, elem)?;
                Ok(Vec::new())
            }
            _ => internal(format!("no operation `{name}`")),
        }
    }

    fn raw_words(&mut self, name: &str, words: Vec<Expr>) -> R<Vec<Expr>> {
        let mut words = words.into_iter();
        let mut next = || {
            words
                .next()
                .ok_or_else(|| format!("internal error: too few words for `{name}`"))
        };
        let result = match name {
            "__peek" => next()?.load(0),
            "__peek8" => match next()?.load(0) {
                Expr::Load(at, offset) => Expr::LoadByte(at, offset),
                other => other,
            },
            "__poke" | "__poke8" => {
                let (at, value) = (next()?, next()?);
                self.out.push(match (name, at.load(0)) {
                    ("__poke", Expr::Load(at, offset)) => Stmt::Poke {
                        at: *at,
                        offset,
                        value,
                    },
                    (_, Expr::Load(at, offset)) => Stmt::StoreByte {
                        at: super::add(*at, i64::from(offset)),
                        value,
                    },
                    _ => return internal("a store to nowhere"),
                });
                return Ok(Vec::new());
            }
            "__system" => Expr::Call(Callee::Rt(Rt::System), words.collect()),
            "__call" => Expr::call(crate::pe::CALL, words.collect()),
            "__heap" => {
                self.knows_threads = true;
                Expr::routine(self.threads.map_or(Rt::Heap, Rt::ThreadHeap), Vec::new())
            }
            "__shared" => Expr::routine(Rt::Heap, Vec::new()),
            "__threads" => {
                self.knows_threads = true;
                Expr::Const(i64::from(self.threads.is_some()))
            }
            "__exchange" => Expr::routine(Rt::Swap, words.collect()),
            "__exchange_if" => Expr::routine(Rt::Cas, words.collect()),
            "__fetch_add" => Expr::routine(Rt::FetchAdd, words.collect()),
            "__look" => Expr::routine(Rt::Look, words.collect()),
            "__pause" => {
                self.out
                    .push(Stmt::Do(Expr::routine(Rt::Pause, Vec::new())));
                return Ok(Vec::new());
            }
            "__start_thread" => {
                self.need(Instance::Fn(crate::link::THREAD_MAIN, &[]));
                Expr::call(crate::link::START_THREAD, words.collect())
            }
            "__divide" => Expr::routine(Rt::Divide, words.collect()),
            "__high" => Expr::bin(Bin::High, next()?, next()?),
            "__sqrt" => Expr::Un(Un::Sqrt, Box::new(next()?)),
            "__mul_mod" => Expr::Call(Callee::Rt(Rt::MulMod), words.collect()),
            _ => return internal(format!("no operation `{name}`")),
        };
        Ok(vec![result])
    }

    /// Runs `failing` when `fine` is 0, which has to end the program.
    fn unless(&mut self, fine: Expr, failing: impl FnOnce(&mut Self) -> R<()>) -> R<()> {
        let mark = self.vars.len();
        let (stmts, _) = self.way(failing)?;
        self.vars.truncate(mark);
        self.out.push(Stmt::If(fine, Vec::new(), stmts));
        Ok(())
    }

    fn assert(&mut self, n: &'a Node) -> R<()> {
        let fine = self.word(&n.kids[0])?;
        self.unless(fine, |s| {
            if n.kids.len() > 1 {
                return s.panic(n, 1);
            }
            s.panic_with(n, Expr::Text("assertion failed".to_string()));
            Ok(())
        })
    }

    fn assert_eq(&mut self, n: &'a Node) -> R<()> {
        let ty = self.ty(&n.kids[0])?.target();
        let mut both = vec![self.lend_apart(&n.kids[0], ty, &n.kids[1..])?];
        let right = self.after(&mut both, |s| s.lend(&n.kids[1], ty))?;
        both.push(right);
        self.hold_all(&mut both);
        let same = self.equal(ty, both[0].clone(), both[1].clone())?;
        self.unless(same, |s| {
            let mut out = Expr::Text(String::new());
            if n.kids.len() > 2 {
                (out, _) = s.message(n, 2, ": ")?;
            }
            for (what, value) in ["left is ", ", right is "].iter().zip(both) {
                out = s.runtime("__add", vec![out, Expr::Text((*what).to_string())]);
                out = s.shown(out, ty, value, true)?;
            }
            s.panic_with(n, out);
            Ok(())
        })
    }

    pub(super) fn panic_with(&mut self, n: &Node, message: Expr) {
        let mut words = vec![message];
        words.extend(self.blame(n));
        let call = self.runtime("__panic", words);
        self.out.push(Stmt::Do(call));
        self.flow.stopped = true;
    }

    /// Hands a text to a function of the runtime, and frees it if it was built.
    pub(super) fn say(&mut self, function: &'static str, mut text: Expr, owned: bool) {
        if owned {
            text = self.steady(text);
        }
        let call = self.runtime(function, vec![text.clone()]);
        self.out.push(Stmt::Do(call));
        if owned {
            let free = self.runtime("__drop_list", vec![text]);
            self.out.push(Stmt::Do(free));
        }
    }

    /// The same with what `Name::default()` gives for an entry that was not there.
    pub(super) fn started_slot(&mut self, n: &'a Node, base: Spot, value: Ty) -> R<Expr> {
        let Ty::Named(kind, types @ [key, _]) = base.ty else {
            return internal("this is no map");
        };
        let (function, is_there) = match kind {
            "BTreeMap" => ("__btree_slot", "std::BTreeMap::contains"),
            _ => ("__map_slot", "std::map::contains"),
        };
        let mut words = vec![base.place.address()?];
        let at = self.after(&mut words, |s| s.lend(&n.kids[1], *key))?;
        words.push(at);
        self.hold_all(&mut words);
        let was_there = self.library(is_there, types, words.clone());
        let was_there = self.steady(was_there);
        let slot = self.library(function, types, words);
        let slot = self.steady(slot);
        let begin = self.aside(|s| {
            let words = s.start_value(value)?;
            s.write(Place::at(slot.clone()), words)
        })?;
        self.out.push(Stmt::If(was_there, Vec::new(), begin));
        Ok(slot)
    }

    /// The address of the value of a map under a key, which is added if need be.
    pub(super) fn map_slot(&mut self, n: &'a Node, base: Spot) -> R<Expr> {
        let Ty::Named(kind, types @ [key, _]) = base.ty else {
            return internal("this is no map");
        };
        let function = match kind {
            "BTreeMap" => "__btree_slot",
            _ => "__map_slot",
        };
        let mut words = vec![base.place.address()?];
        let at = self.after(&mut words, |s| s.lend(&n.kids[1], *key))?;
        words.push(at);
        Ok(self.library(function, types, words))
    }

    /// `-1`, 0 or 1 for two words in order.
    pub(super) fn sign(&mut self, less: Bin, greater: Bin, a: Expr, b: Expr) -> Expr {
        let (a, b) = {
            let mut both = [a, b];
            self.hold_all(&mut both);
            let [a, b] = both;
            (a, b)
        };
        let above = Expr::bin(greater, a.clone(), b.clone());
        Expr::bin(Bin::Sub, above, Expr::bin(less, a, b))
    }
}
