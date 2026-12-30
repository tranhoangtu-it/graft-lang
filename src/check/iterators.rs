//! What gives its values one by one: types of the program with a function `next`, open ranges
//! and chains of the functions of `iter`. There may be no end to the values, so nothing makes
//! a list of them unless the program says so.

use crate::ast::{Kind, Node};
use crate::defs::{Signatures, LIBRARY};
use crate::diag::Fix;
use crate::patch::PatchOp;
use crate::types::{Ty, BUILTIN_TYPES};

use super::context::{Cx, Held};
use super::places::{Looked, Movable, Writable};
use super::Checker;

/// A place that a chain goes through or that a function in it uses, by its variable, and
/// whether it changes.
pub(super) type Used = (usize, String, bool);

/// The type of what gives a `T` after the other.
pub(crate) fn iter_of(ty: Ty) -> Ty {
    Ty::with_args("iter", &[ty])
}

/// The type of the values of a chain.
pub(crate) fn chained(ty: Ty) -> Option<Ty> {
    match ty {
        Ty::Named("iter", [t]) => Some(*t),
        _ => None,
    }
}

/// Whether part of a type is a chain, or all of it if `whole` counts.
fn has_chain(ty: Ty, whole: bool) -> bool {
    let is_one = chained(ty).is_some();
    is_one && whole
        || match ty {
            Ty::Vec(e) | Ty::Ref(e, _) => has_chain(*e, true),
            Ty::Named(_, args) => args.iter().any(|a| has_chain(*a, true)),
            _ => false,
        }
}

/// The type of the values that a type of the program gives with its function `next`.
pub(crate) fn given_by(sigs: &Signatures, ty: Ty) -> Option<Ty> {
    let Ty::Named(name, args) = ty else {
        return None;
    };
    if BUILTIN_TYPES.contains(&name) || crate::types::is_tuple(name) {
        return None;
    }
    let sig = sigs.function(&format!("{name}::next"))?;
    let ([Ty::Ref(own, true)], Ty::Named("option", [given])) = (sig.params.as_slice(), sig.ret)
    else {
        return None;
    };
    let is_own = matches!(**own, Ty::Named(n, a) if n == name && a.len() == args.len());
    (is_own && sig.generics.len() == args.len()).then(|| given.subst(&sig.generics, args))
}

/// Whether what gives the values can be asked again after this function of `iter`, which takes
/// `&mut self` in Rust.
pub(crate) fn goes_on_after(function: &str) -> bool {
    const ASKS: [&str; 10] = [
        "next", "by_ref", "peek", "next_if", "find", "find_map", "position", "any", "all", "get",
    ];
    ASKS.contains(&function)
}

/// What `stdin().lines().next()` and `stdin().lines().map(f).take(n)` are without reading more
/// lines than that: the call `n` of `first` or `take` with `stdin().lines_up_to(n)` in it.
pub(super) fn only_some_lines(n: &Node) -> Option<Node> {
    fn up_to(n: &Node, count: &Node) -> Option<Node> {
        let Some(Ty::Named(function, _)) = n.target.get() else {
            return None;
        };
        let mut better = n.clone();
        match function {
            "std::Stdin::lines" => {
                better.val = ".lines_up_to".to_string();
                better.kids.push(count.clone());
            }
            "std::vec::map" | "std::vec::enumerate" => {
                better.kids[0] = up_to(n.kids.first()?, count)?;
            }
            _ => return None,
        }
        Some(better)
    }
    let one = Node::new(Kind::Int, "1", vec![]);
    match n.kids.as_slice() {
        [lines] => {
            let mut better = n.clone();
            better.kids[0] = up_to(lines, &one)?;
            Some(better)
        }
        [lines, count] => up_to(lines, count),
        _ => None,
    }
}

/// The function that says what a loop over a type of the program goes through, and what that is.
pub(crate) fn gone_through(sigs: &Signatures, ty: Ty) -> Option<(&'static str, Ty)> {
    let Ty::Named(name, args) = ty else {
        return None;
    };
    if BUILTIN_TYPES.contains(&name) || crate::types::is_tuple(name) {
        return None;
    }
    let full = format!("{name}::into_iter");
    let sig = sigs.function(&full)?;
    let fits = sig.params.len() == 1 && sig.generics.len() == args.len();
    fits.then(|| {
        (
            crate::types::intern(&full),
            sig.ret.subst(&sig.generics, args),
        )
    })
}

/// The note on a name whose values are taken where they are, so that it goes on after the
/// chain. Nothing else has this name.
pub(crate) const IN_PLACE: &str = "in its place";

/// What to say about a chain in a place where it cannot be.
const ONLY_HERE: &str = "what gives its values one by one can be used where it is made, or be given a name with `let` and used in the same function; `.collect()` makes a list of the values, if there is an end to them";

impl<'s> Checker<'s> {
    /// The type of the values of something that gives them one by one, or of a collection.
    pub(super) fn values_of(&self, ty: Ty) -> Option<Ty> {
        chained(ty)
            .or_else(|| given_by(self.sigs, ty))
            .or_else(|| ty.element())
            .or_else(|| ty.items())
    }

    /// Whether the values come one by one, so that there may be no end to them.
    pub(super) fn is_chain(&self, ty: Ty) -> bool {
        chained(ty).is_some() || given_by(self.sigs, ty).is_some()
    }

    /// The argument of a function that goes through values one by one. Returns the places that
    /// have to stay as they are until it is done. `keeps` is whether what the values come
    /// from goes on afterwards, as with `next` and `by_ref`.
    pub(super) fn gone_through<'a>(
        &mut self,
        a: &'a Node,
        elem: Ty,
        known: Option<Looked>,
        keeps: bool,
        cx: &mut Cx<'a>,
    ) -> Vec<Used> {
        let want = iter_of(elem);
        let looked = match known {
            Some(l) => l,
            None => match self.peel(a, Some(want), cx) {
                Some(l) => l,
                None => return Vec::new(),
            },
        };
        let got = cx.resolve(looked.ty);
        let fits = self.values_of(got).is_some_and(|t| cx.unify(elem, t));
        if !fits {
            self.mismatch(cx, a, cx.resolve(want), got, "argument");
            return Vec::new();
        }
        let inner = if a.kind == Kind::Ref { &a.kids[0] } else { a };
        let mut used = cx
            .chains
            .get(&(std::ptr::from_ref(inner) as usize))
            .cloned()
            .unwrap_or_default();
        let place = looked.var_and_path().map(|(v, p)| (v, p.to_string()));
        // `&mut numbers` goes on after this, and so does a deque that is emptied.
        let changes = keeps || a.kind == Kind::Ref && a.val == "&mut";
        let is_emptied = matches!(got, Ty::Named("deque", _)) && changes;
        if keeps && !self.is_chain(got) && !is_emptied && looked.spot.is_some() {
            let msg = format!(
                "a `{}` stays as it is when somebody goes through it; `to_deque` makes something of it that the values are taken out of",
                got.name()
            );
            self.error(cx, "E0201", a, msg, None);
            return used;
        }
        if !self.is_chain(got) && !is_emptied {
            used.extend(place.map(|(v, p)| (v, p, false)));
            return used;
        }
        let is_there = looked.spot.as_ref().is_some_and(|s| s.var.is_some());
        if !is_there {
            return used;
        }
        if changes
            || looked
                .spot
                .as_ref()
                .is_some_and(|s| s.movable == Movable::Borrowed && s.writable == Writable::Yes)
        {
            if self.writable(inner, looked.spot.as_ref(), cx) {
                if let Some((var, path)) = place {
                    self.may_write(var, &path, "changed", a, cx);
                    used.push((var, path, true));
                    if inner.kind != Kind::Call {
                        cx.note_target(inner, IN_PLACE, &[]);
                    }
                }
            }
            return used;
        }
        self.consume(inner, &looked, cx);
        used
    }

    /// The fix that makes a deque of a list, where it stands in the call or where the variable
    /// that is lent gets it.
    pub(super) fn made_deque(&self, a: &Node, looked: &Looked, cx: &Cx<'_>) -> Option<Fix> {
        let lent = a.kids.first().filter(|_| a.kind == Kind::Ref)?;
        let deque = |list: &Node| Node::new(Kind::Call, ".to_deque", vec![list.clone()]);
        let how = "make something of the list that the values are taken out of";
        if lent.kind == Kind::Call {
            let better = Node::new(Kind::Ref, "&mut", vec![deque(lent)]);
            return Some(self.swap(cx, a, &better, how.to_string()));
        }
        let decl = looked.var().and_then(|v| cx.vars[v].decl)?;
        let is_open = decl.kind == Kind::LetMut && decl.kids[0].val == "_";
        if !is_open || lent.kind != Kind::Var {
            return None;
        }
        let mut better = decl.clone();
        better.kids[1] = deque(&decl.kids[1]);
        let text = crate::printer::print_snippet(&better);
        let op = PatchOp::replace(cx.path_of(decl)?, decl.hash(), text);
        Some(Fix::new(how, op))
    }

    /// Notes what a chain uses, for the functions that go on with it.
    pub(super) fn note_chain(n: &Node, ret: Ty, cx: &mut Cx<'_>) {
        let used = std::mem::take(&mut cx.used_by_call);
        if chained(cx.resolve(ret)).is_some() {
            cx.chains.insert(std::ptr::from_ref(n) as usize, used);
        }
    }

    /// Reports a chain inside of another value, or as the type argument of a function that
    /// knows nothing about it.
    pub(super) fn only_here(&mut self, n: &Node, ty: Ty, whole: bool, cx: &Cx<'_>) -> bool {
        let is_wrong = has_chain(cx.resolve(ty), whole);
        if is_wrong && !self.sigs.runtime {
            self.error(cx, "E0801", n, ONLY_HERE.to_string(), None);
        }
        is_wrong
    }

    /// Whether the function called goes through values one by one.
    pub(super) fn is_of_chains(full: &str) -> bool {
        full.strip_prefix(LIBRARY)
            .is_some_and(|rest| rest.starts_with("::iter::"))
    }

    /// `zip` and `chain` of a list with something that gives its values one by one are not
    /// done for the whole list at once.
    pub(super) fn chain_beside<'a>(
        &mut self,
        n: &'a Node,
        full: &str,
        cx: &mut Cx<'a>,
    ) -> Option<String> {
        let function = full
            .strip_prefix("std::vec::")
            .or(full.strip_prefix("std::range::"))?;
        if !matches!(function, "zip" | "chain") || n.kids.len() != 2 {
            return None;
        }
        let other = self.child(n, 1, cx, |c, a, cx| c.peel(a, None, cx))?;
        self.is_chain(cx.resolve(other.ty))
            .then(|| format!("std::iter::{function}"))
    }

    /// What a function returns that gives values one by one, but says that it gives a list.
    pub(super) fn returns_chain(&mut self, n: &Node, ret: Ty, got: Ty, cx: &Cx<'_>) -> bool {
        let (Ty::Vec(elem), true) = (ret, self.is_chain(got)) else {
            return false;
        };
        let Some(given) = self
            .values_of(got)
            .filter(|t| t.is_open() || *t == *elem || t.is_whole() && elem.is_whole())
        else {
            return false;
        };
        let better = match chained(got) {
            Some(_) => iter_of(if given.is_open() { *elem } else { given }),
            None => got,
        };
        let node = &cx.f.kids[1];
        let how = format!("say that it returns `{}`", better.name());
        let fix = Fix::new(
            how,
            PatchOp::replace(format!("{}/ret", cx.f.val), node.hash(), better.name()),
        );
        let msg = format!(
            "this gives its values one by one, and there may be no end to them, so it is no `{}`",
            ret.name()
        );
        self.error(cx, "E0201", n, msg, Some(fix));
        true
    }

    /// A function whose result gives values one by one is put in where it is called, so it has
    /// to end in the one chain that does.
    pub(super) fn check_generator(&mut self, f: &Node, cx: &Cx<'_>) {
        if chained(cx.ret).is_none() || self.sigs.runtime {
            return;
        }
        fn returns(n: &Node) -> usize {
            match n.kind {
                Kind::Lambda => 0,
                _ => {
                    usize::from(matches!(n.kind, Kind::Return | Kind::Try))
                        + n.kids.iter().map(returns).sum::<usize>()
                }
            }
        }
        fn calls(n: &Node, full: &str) -> bool {
            matches!(n.target.get(), Some(Ty::Named(name, _)) if name == full)
                || n.kids.iter().any(|k| calls(k, full))
        }
        let body = &f.kids[3];
        let ends_so = body.kids.last().is_some_and(|s| {
            let value = s.kids.first().filter(|_| s.kind == Kind::Return);
            value.is_some_and(|v| !matches!(v.kind, Kind::If | Kind::Match | Kind::Loop))
        });
        if !ends_so || returns(body) != 1 || calls(body, &f.val) {
            let msg = "a function that gives values one by one ends in the one chain that does, and returns nowhere else; a `struct` with a function `fn next(&mut self) -> Option<T>` can do more";
            self.error(cx, "E0801", body, msg.to_string(), None);
        }
    }

    /// Reports the chains of a function that are somewhere where nothing goes through them.
    pub(super) fn chains_in_place(&mut self, f: &Node, cx: &Cx<'_>) {
        fn misplaced(n: &Node, ret: Ty) -> Option<&Node> {
            let of_library = |n: &Node| matches!(n.target.get(), Some(Ty::Named(name, _)) if name.starts_with("std::") || name == super::conversions::SAME);
            let may = match n.kind {
                Kind::Call => of_library(n),
                Kind::ForEach | Kind::Let | Kind::LetMut | Kind::Ref => true,
                Kind::Return => chained(ret).is_some(),
                _ => false,
            };
            let is_chain = |k: &&Node| {
                !matches!(k.kind, Kind::Type | Kind::Let | Kind::LetMut)
                    && k.ty.get().and_then(chained).is_some()
            };
            let wrong = n.kids.iter().filter(|_| !may).find(is_chain);
            wrong.or_else(|| n.kids.iter().find_map(|k| misplaced(k, ret)))
        }
        if cx.chains.is_empty() || self.sigs.runtime {
            return;
        }
        if let Some(n) = misplaced(&f.kids[3], cx.ret) {
            let path = cx.path_of(n).unwrap_or_default();
            self.emit("E0801", ONLY_HERE.to_string(), n.span, path, None);
        }
    }

    /// Reports a chain whose functions print or change something where a list is made of its
    /// values before the last function sees them, or sees them the other way round: Rust calls
    /// one function after the other for each value.
    pub(super) fn chains_in_order(&mut self, f: &Node, cx: &Cx<'_>) {
        // Those that call their own function for each value.
        const FOR_EACH: [&str; 10] = [
            "min_by_key",
            "max_by_key",
            "least_by_key",
            "greatest_by_key",
            "min_by",
            "max_by",
            "least_by",
            "greatest_by",
            "reduce",
            "partition",
        ];
        // Those that need not see all values, and those that begin at the end.
        const OTHERS: [&str; 5] = ["rev", "rposition", "try_fold", "try_fold_ok", "is_sorted"];
        // Whether such a function is called for the values of a chain that `n` ends.
        fn is_chain(n: &Node) -> bool {
            let is_function = |full: &str| {
                full != "std::vec::to_vec"
                    && ["std::vec::", "std::range::", "std::iter::"]
                        .iter()
                        .any(|of| full.starts_with(of))
            };
            matches!((n.kind, n.target.get()), (Kind::Call, Some(Ty::Named(full, _))) if is_function(full))
                && (n.kids[1..].iter().any(super::acts) || n.kids.first().is_some_and(is_chain))
        }
        // Whether the chain up to `n` has a `flat_map` whose lambda makes a list by functions that
        // show: all of them are called for the whole list, before anything after the `flat_map`.
        fn makes_lists(n: &Node) -> bool {
            let Some(from) = n.kids.first().filter(|_| n.kind == Kind::Call) else {
                return false;
            };
            fn last(n: &Node) -> &Node {
                match (n.kind, n.kids.last()) {
                    (Kind::Lambda | Kind::Block | Kind::Return | Kind::ExprStmt, Some(k)) => {
                        last(k)
                    }
                    _ => n,
                }
            }
            let is_flat = matches!(
                n.target.get(),
                Some(Ty::Named("std::vec::flat_map" | "std::range::flat_map", _))
            );
            is_flat
                && n.kids[1..]
                    .iter()
                    .any(|f| crate::lower::acting(last(f)).0 > 0)
                || makes_lists(from)
        }
        fn wrong(n: &Node) -> Option<(&Node, &'static str)> {
            let of_iter = |full: &str| full.starts_with("std::iter::");
            let is_whole = !matches!(n.target.get(), Some(Ty::Named(full, _)) if of_iter(full));
            if n.kind == Kind::Call && n.val == ".peekable" && is_whole && is_chain(&n.kids[0]) {
                return Some((n, "peekable"));
            }
            let (count, is_cut) = crate::lower::acting(n);
            if (count > 1 || is_cut) && makes_lists(n) {
                return Some((n, "flat_map"));
            }
            let function = match (n.kind, n.target.get()) {
                // It goes through the values that it got in the first round again.
                (Kind::Call, Some(Ty::Named("std::iter::cycle", _))) if is_chain(&n.kids[0]) => {
                    return Some((n, "cycle"));
                }
                (Kind::Call, Some(Ty::Named(full, _))) => full.strip_prefix("std::vec::"),
                _ => None,
            };
            let shows = |f: &&str| {
                let acts = n.kids[1..].iter().any(super::acts);
                let asks = OTHERS.contains(f) || acts && FOR_EACH.contains(f);
                let of = n.kids.first();
                let gives =
                    |k: &Node| matches!(k.target.get(), Some(Ty::Named(of, _)) if of_iter(of));
                let one_by_one = of.is_some_and(|k| gives(k) && is_chain(k));
                asks && (one_by_one || crate::lower::acting(&n.kids[0]).0 > 0)
            };
            let here = function.filter(shows).map(|f| (n, f));
            here.or_else(|| n.kids.iter().find_map(wrong))
        }
        if self.sigs.runtime {
            return;
        }
        if let Some((n, function)) = wrong(&f.kids[3]) {
            let path = cx.path_of(n).unwrap_or_default();
            let function = function.replace("least", "min").replace("greatest", "max");
            let how = match function.as_str() {
                "cycle" => {
                    "again in every round of `cycle`, where they are called once here".to_string()
                }
                "peekable" => {
                    "only when the next value is asked for, where all are called at once here"
                        .to_string()
                }
                "flat_map" => {
                    "one after the other for each value that `flat_map` gives, where those inside of it are called for a whole list here"
                        .to_string()
                }
                _ => format!("in another order for `{function}` than they are called here"),
            };
            let msg = format!(
                "the functions of this chain print or change something, and Rust calls them {how}; give the list before it a name, `let all: Vec<_> = .. .collect();`, and go on with that, or write a loop"
            );
            self.emit("E0408", msg, n.span, path, None);
        }
    }

    /// Holds what a chain uses as long as one of the names is used, or for a loop.
    pub(super) fn hold_used<'a>(
        used: Vec<Used>,
        by: &str,
        names: Option<Vec<&'a str>>,
        (depth, since): (usize, usize),
        cx: &mut Cx<'a>,
    ) {
        for (var, path, mutable) in used {
            cx.held.push(Held {
                var,
                path,
                mutable,
                by: by.to_string(),
                taker: None,
                names: names.clone(),
                depth,
                since,
                cursor: None,
                is_part: false,
            });
        }
    }

    /// `a..` as a value: the numbers from `a` on.
    pub(super) fn open_range<'a>(&mut self, n: &'a Node, cx: &mut Cx<'a>) -> Ty {
        let is_char =
            n.kids[0].kind == Kind::Char || self.operand_ahead(n, 0, cx) == Some(Ty::Char);
        let kind = match is_char {
            true => Ty::Char,
            false => cx.written_number(None),
        };
        self.ends(n, kind, cx);
        cx.chains.insert(std::ptr::from_ref(n) as usize, Vec::new());
        if is_char {
            return iter_of(kind);
        }
        let kind = n.kids[0]
            .ty
            .get()
            .filter(|t| t.is_whole())
            .unwrap_or(Ty::I64);
        iter_of(kind)
    }
}
