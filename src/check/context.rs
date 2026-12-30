//! What the checker knows at one point of a function: the variables in scope, the
//! types worked out so far, which values have been moved away and which are
//! borrowed by an enclosing loop or match, or by another variable.

use std::collections::{HashMap, HashSet};

use crate::ast::{child_label, Kind, Node};
use crate::defs::Signatures;
use crate::diag::Diagnostic;
use crate::names;
use crate::types::{Ty, LEN};

use super::conversions::{becomes_error, Leaving};
use super::iterators::Used;
use super::places::Looked;

pub(super) struct Var<'a> {
    pub(super) name: &'a str,
    /// The declared type, `&T` included. `None` when the initializer already
    /// failed to check, so that one mistake is reported once.
    pub(super) ty: Option<Ty>,
    pub(super) mutable: bool,
    /// The `let` that declared it.
    pub(super) decl: Option<&'a Node>,
    /// What the `match` or the loop that made it looks into.
    pub(super) lender: Option<&'a Node>,
    /// The variable that is part of, going through others that only look.
    pub(super) of: Option<usize>,
    /// The loop or the arm that took its value out of another variable.
    pub(super) taker: Option<usize>,
}

/// A loop or an arm of a `match` that takes a variable apart. It does so because it
/// may; when the variable turns out to be needed later, and nothing it bound was moved
/// on for good, it only looks instead.
pub(super) struct Taker<'a> {
    /// What it takes apart.
    from: &'a Node,
    /// The owning variables it binds.
    binds: Vec<usize>,
    /// The nodes that note the type of what it finds, whether that gets a name or not.
    notes: Vec<&'a Node>,
    /// What was moved out of them: by another taker, or for good.
    moved_on: Vec<Option<usize>>,
    /// Whether what it takes apart got a new value meanwhile.
    is_stale: bool,
    looks: bool,
}

/// A value that is no longer in its variable, or in part of it.
#[derive(Clone)]
pub(super) struct Moved<'a> {
    pub(super) var: usize,
    /// The fields after the variable, empty for all of it.
    pub(super) path: String,
    /// The expression that took it.
    pub(super) by: &'a Node,
    /// The loop or the arm it was taken apart for.
    pub(super) taker: Option<usize>,
    /// Its type, which may not be known yet: if it turns out to be one that is copied,
    /// nothing was moved.
    pub(super) ty: Ty,
}

/// What holds on every way to the current point.
#[derive(Clone)]
pub(super) struct Flow<'a> {
    pub(super) moved: Vec<Moved<'a>>,
    /// Variables that got a new value since the start of a loop around this point:
    /// the variable, and how many loops are around that loop.
    pub(super) renewed: Vec<(usize, usize)>,
    pub(super) reachable: bool,
}

impl<'a> Flow<'a> {
    pub(super) fn join(self, other: Flow<'a>) -> Flow<'a> {
        if !self.reachable {
            return other;
        }
        if !other.reachable {
            return self;
        }
        let mut both = self;
        both.renewed.retain(|r| other.renewed.contains(r));
        for m in other.moved {
            if !both.has(&m) {
                both.moved.push(m);
            }
        }
        both
    }

    pub(super) fn has(&self, m: &Moved<'_>) -> bool {
        self.moved
            .iter()
            .any(|x| x.var == m.var && x.path == m.path && x.taker == m.taker)
    }
}

pub(super) struct Loop<'a> {
    pub(super) label: &'a str,
    /// The type of the value a `break` gives, for a `loop` that has one.
    pub(super) result: Option<Ty>,
    /// How many variables there were before the loop.
    pub(super) vars: usize,
    pub(super) breaks: Vec<Flow<'a>>,
    pub(super) continues: Vec<Flow<'a>>,
    /// Uses of what a variable held when a round of the loop began.
    pub(super) uses: Vec<(usize, String)>,
    /// Where the part of the log starts that is about its rounds.
    pub(super) mark: usize,
}

/// A variable that is looked into: by a loop or a match around the current point, or by
/// another variable.
pub(super) struct Held<'a> {
    pub(super) var: usize,
    /// The fields after the variable: only that part of it is looked into.
    pub(super) path: String,
    pub(super) mutable: bool,
    /// What does, for messages.
    pub(super) by: String,
    /// Set for one that takes the variable apart. It is in nobody's way unless it
    /// comes to only look.
    pub(super) taker: Option<usize>,
    /// The names it is looked into by, which matter as long as they are mentioned. None
    /// for a loop, which goes on by itself.
    pub(super) names: Option<Vec<&'a str>>,
    /// How far down the current path the node is that has these names: an arm, or a block
    /// with the statement that declares the name.
    pub(super) depth: usize,
    pub(super) since: usize,
    /// Set for a variable that stands for one place after the other: what else those are in.
    pub(super) cursor: Option<(usize, Vec<usize>)>,
    /// It is a part of a list, which is lent up to the end of the last statement of the block
    /// that mentions one of the names.
    pub(super) is_part: bool,
}

/// One use of a variable that matters to a borrow made in the same expression.
#[derive(Clone)]
pub(super) struct Access {
    pub(super) var: usize,
    /// The fields after the variable.
    pub(super) path: String,
    pub(super) write: bool,
    /// The loop or the arm that takes the variable apart.
    pub(super) taker: Option<usize>,
}

/// Whether one field path lies on the way to the other, or they are the same.
pub(crate) fn overlap(a: &str, b: &str) -> bool {
    let within = |outer: &str, inner: &str| {
        outer.is_empty()
            || inner
                .strip_prefix(outer)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    };
    within(a, b) || within(b, a)
}

/// The variable that an expression names a part of.
fn root(n: &Node) -> Option<&str> {
    match n.kind {
        Kind::Var => n.val.split('.').next(),
        Kind::Ref | Kind::Field | Kind::Index | Kind::Unary => root(&n.kids[0]),
        _ => None,
    }
}

/// Whether an expression or a statement mentions one of the variables.
fn mentions(n: &Node, names: &[&str]) -> bool {
    // What gives one of the names to another variable for the last of its parts.
    let own: Vec<&str> = match n.kind {
        Kind::Block => return any_mentions(&n.kids, names),
        Kind::Lambda => {
            let (_, binds) = n.kids.split_last().unwrap_or((n, &[]));
            binds.iter().flat_map(|b| names::all(&b.val)).collect()
        }
        Kind::Arm => bound_in(n).collect(),
        Kind::ForEach => names::all(&n.val).collect(),
        _ => Vec::new(),
    };
    if own.iter().any(|o| names.contains(o)) {
        let left: Vec<&str> = names.iter().copied().filter(|n| !own.contains(n)).collect();
        // The condition of an arm knows the names already, and what a loop goes over not yet.
        let first = if n.kind == Kind::ForEach { 1 } else { 0 };
        return n.kids[..first].iter().any(|k| mentions(k, names))
            || n.kids[first..].iter().any(|k| mentions(k, &left));
    }
    let is_name = matches!(n.kind, Kind::Var | Kind::Call | Kind::Assign);
    let root = n.val.split('.').next().unwrap_or(&n.val);
    is_name && names.contains(&root) || n.kids.iter().any(|k| mentions(k, names))
}

/// The names an arm of a `match` gives to what it finds.
pub(super) fn bound_in(arm: &Node) -> impl Iterator<Item = &str> {
    crate::ast::patterns(arm)
        .iter()
        .flat_map(crate::ast::binding)
        .flat_map(|n| names::all(&n.val))
}

/// Whether one of the statements mentions one of the names, before it gives that name to
/// something else.
fn any_mentions(statements: &[Node], names: &[&str]) -> bool {
    let mut names = names.to_vec();
    for s in statements {
        if mentions(s, &names) {
            return true;
        }
        renamed(s, &mut names);
    }
    false
}

fn is_let(s: &Node) -> bool {
    matches!(s.kind, Kind::Let | Kind::LetMut | Kind::LetTuple)
}

/// Leaves out the names that a `let` gives to other variables.
fn renamed(s: &Node, names: &mut Vec<&str>) {
    if is_let(s) {
        names.retain(|n| !names::all(&s.val).any(|new| new == *n));
    }
}

/// Whether a function mentions a variable of this name behind the node `at`.
pub(super) fn mentioned_after(function: &Node, at: &Node, name: &str) -> bool {
    fn go(n: &Node, at: &Node, name: &str, is_after: &mut bool) -> bool {
        if std::ptr::eq(n, at) {
            *is_after = true;
            return false;
        }
        let is_name = matches!(n.kind, Kind::Var | Kind::Call | Kind::Assign)
            && n.val.split('.').next() == Some(name);
        *is_after && is_name || n.kids.iter().any(|k| go(k, at, name, is_after))
    }
    go(function, at, name, &mut false)
}

/// The innermost block on the way down that a `return`, a `break` or a `continue` leaves
/// for good after the current point, by its place in `path`, and where that is in the
/// block. A loop on the way would only start again.
fn leaves_at(n: &Node, path: &[(Kind, usize)]) -> Option<(usize, usize)> {
    let mut n = n;
    let mut found = None;
    for (level, (_, at)) in path.iter().enumerate() {
        match n.kind {
            Kind::While | Kind::Loop | Kind::ForEach | Kind::ForRange | Kind::ForThrough => {
                return None;
            }
            Kind::Block => {
                let jumps =
                    |s: &Node| matches!(s.kind, Kind::Return | Kind::Break | Kind::Continue);
                let mut later = n.kids.iter().enumerate().skip(*at);
                if let Some((end, _)) = later.find(|(_, s)| jumps(s)) {
                    found = Some((level, end + 1));
                }
            }
            Kind::Lambda => return None,
            _ => {}
        }
        n = &n.kids[*at];
    }
    found
}

/// The last of the statements from `since` on that mentions the variable, or another one that
/// was made of it.
pub(crate) fn last_use(statements: &[Node], since: usize, name: &str) -> Option<usize> {
    let mut names = vec![name];
    let mut last = None;
    for (i, s) in statements.iter().enumerate().skip(since) {
        if mentions(s, &names) {
            last = Some(i);
        }
        let borrows = borrows_from(s, &names);
        renamed(s, &mut names);
        if borrows {
            names.extend(names::all(&s.val));
        }
    }
    last
}

/// Whether a statement declares variables that borrow from one of the names.
fn borrows_from(s: &Node, names: &[&str]) -> bool {
    let is_place = |s: &Node| s.ty.get().is_some_and(super::lending::has_place);
    let looks = |s: &Node| matches!(s.kids[1].kind, Kind::Ref | Kind::Lambda) || is_place(s);
    is_let(s) && looks(s) && mentions(&s.kids[1], names)
}

/// Whether one of the names may still be used after the current point. The point is at
/// the end of `path`, which leads down from `n`; the names are known in there from the
/// statement after `since` on.
fn is_used_later<'a>(
    n: &'a Node,
    since: usize,
    path: &[(Kind, usize)],
    mut names: Vec<&'a str>,
) -> bool {
    let mut n = n;
    let left = leaves_at(n, path);
    for (i, (_, on_the_way)) in path.iter().enumerate() {
        let at = *on_the_way;
        // What comes after a block that is left before its end is not reached from here.
        let (is_reached, end) = match left {
            Some((level, _)) if i < level => (false, 0),
            Some((level, end)) if i == level => (true, end),
            _ => (true, n.kids.len()),
        };
        match n.kind {
            Kind::Block => {
                let from = if i == 0 { since } else { 0 };
                for s in n.kids.get(from..at).unwrap_or_default() {
                    // What borrows from a borrow counts with it.
                    let borrows = borrows_from(s, &names);
                    renamed(s, &mut names);
                    if borrows {
                        names.extend(names::all(&s.val));
                    }
                }
                let mut after = names.clone();
                renamed(&n.kids[at], &mut after);
                if is_reached && any_mentions(&n.kids[at + 1..end.max(at + 1)], &after) {
                    return true;
                }
            }
            // The condition is over by then, and only one of the branches runs.
            Kind::If if at > 0 => {}
            Kind::Match if at > 0 => {
                if mentions(&n.kids[0], &names) {
                    names.extend(bound_in(&n.kids[at]));
                }
            }
            // From the condition the way goes on to the block.
            Kind::Arm => {
                if n.kids[at + 1..].iter().any(|k| mentions(k, &names)) {
                    return true;
                }
            }
            _ if !is_reached => {}
            // Nothing else is worked out there: `at = if n.key < key { &mut .. } else { .. };`
            Kind::Let | Kind::LetMut | Kind::LetTuple if at == 1 => {}
            Kind::Loop | Kind::Lambda => return mentions(n, &names),
            _ if n.kids.len() == 1 && !names.contains(&n.val.as_str()) => {}
            _ => return mentions(n, &names),
        }
        n = &n.kids[at];
        // An assignment writes when everything in it has been worked out.
        let assigns = matches!(n.kind, Kind::Assign | Kind::AssignIndex | Kind::AssignTuple);
        if i + 1 == path.len() && assigns {
            return false;
        }
    }
    mentions(n, &names)
}

/// A type that has to have a trait, which is looked at when all types are known.
pub(super) struct Promise<'a> {
    pub(super) ty: Ty,
    pub(super) of: Ty,
    /// The node to blame.
    pub(super) by: &'a Node,
    /// A number in it can be of any kind, since nobody wrote down which.
    pub(super) is_open: bool,
}

/// What a function of the library asks of a type, and the error if the type is not like that.
pub(super) type Demand = (Ty, fn(&Signatures, Ty) -> bool, Diagnostic);

pub(super) struct Cx<'a> {
    pub(super) f: &'a Node,
    pub(super) module: &'a str,
    pub(super) generics: Vec<&'static str>,
    /// What the bounds say that a type of a trait is: `B::Item` for `B: Source<Item = i64>`.
    same: Vec<(Ty, Ty)>,
    /// Which traits its type parameters have.
    pub(super) bounds: Vec<(Ty, Ty)>,
    /// Types that have to have a trait, and the node that says so.
    pub(super) promises: Vec<Promise<'a>>,
    pub(super) effects: Vec<&'a str>,
    /// Effects whose absence was already reported.
    pub(super) reported: Vec<String>,
    pub(super) ret: Ty,
    /// From the function down to the current node.
    pub(super) path: Vec<(Kind, usize)>,
    pub(super) vars: Vec<Var<'a>>,
    /// The variables in scope, innermost last.
    pub(super) scope: Vec<usize>,
    /// What each type variable stands for, once known.
    pub(super) infer: Vec<Option<Ty>>,
    /// The types of expressions that never yield a value.
    never: Vec<u32>,
    /// Nodes noted with a type that was not complete at the time.
    pub(super) open: Vec<&'a Node>,
    pub(super) flow: Flow<'a>,
    pub(super) loops: Vec<Loop<'a>>,
    pub(super) held: Vec<Held<'a>>,
    takers: Vec<Taker<'a>>,
    /// The value a place is about to give away.
    pub(super) giving: Option<&'a Node>,
    /// What looking at the first argument of a builtin found, if that was done already.
    pub(super) peeled: Option<Looked>,
    log: Vec<Access>,
    /// How many variables there are outside of the lambda around this point.
    pub(super) outside: usize,
    /// Something with an effect was called since the start of the lambda.
    pub(super) acts: bool,
    /// Something changed since then that nobody sees from the type of what was called.
    pub(super) unseen: bool,
    /// The same anywhere in the function.
    pub(super) has_unseen: bool,
    /// Whether a function is called that is a value, or handed on as one.
    pub(super) has_values: bool,
    /// Whether one was called that asks how many owners something has.
    pub(super) has_counts: bool,
    /// The name of the loop that comes next.
    pub(super) label: &'a str,
    /// The function that comes next is handed to one that does not keep it.
    pub(super) lends: bool,
    /// Whether the last lambda uses something from around it.
    pub(super) looks_around: bool,
    /// The variables that hold such a lambda, which can do no more than be called.
    pub(super) closures: HashSet<usize>,
    /// The scopes around this point whose threads can use what is around them.
    pub(super) scopes: Vec<super::threads::ThreadScope<'a>>,
    /// The lambda that comes next is for a thread of the innermost scope.
    pub(super) in_scope: bool,
    /// Where the part of the log starts that is about the lambda around this point.
    pub(super) lambda_mark: usize,
    /// The variables that are a `&mut dyn` which can have been made of a value of a known type.
    /// It has no room for one of another type.
    pub(super) lent_objects: HashSet<usize>,
    /// The types written at the call that is being read: `make::<Dog>()`.
    pub(super) type_args: Option<Vec<Ty>>,
    /// The parameters of the function that is called next where it can put a value of any type.
    /// The arguments of the call that is being read which something is read from.
    pub(super) read_from: Vec<*const Node>,
    pub(super) open_slots: Vec<usize>,
    /// Errors about values of a type that was not known yet, which are none if it turns
    /// out to be one that is copied.
    pub(super) doubts: Vec<(Ty, Diagnostic)>,
    /// What library functions ask of types, with the error if one is not like that. In
    /// its message `_` stands for the type.
    pub(super) demands: Vec<Demand>,
    /// The types of what is made of something else if that can be done, and of the errors that
    /// go with them, as long as the first is not known. The third says by which function a
    /// type of the program does that.
    pub(super) readings: Vec<(Ty, Ty, &'static str)>,
    /// Whether whole numbers as they are written have no kind of their own here, see
    /// `unkinded.rs`.
    pub(super) has_kinds: bool,
    /// A whole number of one kind went where the program wrote another one.
    pub(super) mixes: bool,
    /// The types of what was made by a call that leaves it to the place of the value which type
    /// that is.
    pub(super) read: Vec<Ty>,
    /// The same for what functions of the program gave, with their names: whether it was read is
    /// looked at only if nothing says what it is.
    pub(super) made: Vec<(Ty, String)>,
    /// The numbers without a kind, in the order in which they were met.
    pub(super) unkinded: Vec<super::unkinded::Unkinded>,
    /// Errors that leave the function by a `?` and whose types are not known yet.
    pub(super) leaving: Vec<Leaving<'a>>,
    /// The places that values which are places themselves were made of, in the order in
    /// which that was found, and whether they were lent to be changed.
    pub(super) lent: Vec<(usize, String, bool)>,
    /// Those that were lent to the last call, to be changed, or the one that is only looked at
    /// if there is nothing else that a place could be in.
    pub(super) lent_to_call: Vec<(usize, String, bool)>,
    /// What the chains made so far use, by the addresses of their nodes, and what the last
    /// call does.
    pub(super) chains: HashMap<usize, Vec<Used>>,
    /// A lambda of the function does something besides giving a value.
    pub(super) calls_for_each: bool,
    /// The places that lambdas change around them, and those that loops over a call change which
    /// stand in the call, by the addresses of the nodes.
    pub(super) changed_by: Vec<(usize, String)>,
    pub(super) used_by_call: Vec<Used>,
    /// The function of `iter` whose arguments come next, if it is one.
    pub(super) called: Option<String>,
    /// The function that is called next is one of the library.
    pub(super) is_of_library: bool,
    /// The variables that a variable which stands for a place looks into.
    pub(super) origins: HashMap<usize, Vec<usize>>,
    /// The variables that can stand for another place later.
    pub(super) cursors: HashSet<usize>,
    /// Those of them that also come to stand for a part of a list or of a text, which has
    /// room of its own as long as they do.
    pub(super) part_cursors: HashSet<usize>,
    /// The values that such a variable gets by the ways through an `if` or a `match`, by the
    /// addresses of their nodes.
    pub(super) parts: HashSet<usize>,
    /// The variables that these came to stand for a place in so far.
    pub(super) come_to: HashSet<(usize, usize)>,
    /// The names whose places were copied for a value, by the addresses of their nodes.
    pub(super) copied: HashSet<usize>,
    /// The names that a `let` takes over from a pattern as they are, see `taken_over`.
    pub(super) taken_over: HashSet<usize>,
    /// How many parameters the function or the lambda around this point has.
    pub(super) params: usize,
}

impl<'a> Cx<'a> {
    pub(super) fn new(f: &'a Node, sigs: &Signatures) -> Cx<'a> {
        let module = crate::defs::module_of(&f.val);
        let mut generics = crate::defs::generic_names(f);
        if f.kind == Kind::Trait {
            generics.push(crate::traits::SELF);
        }
        let mut bounds = Vec::new();
        let mut same = Vec::new();
        for p in crate::ast::type_params(f) {
            for bound in &p.kids {
                let of = sigs.resolve_type(crate::defs::written_bound(bound), module, &generics);
                let param = Ty::Param(crate::types::intern(&p.val));
                if let Ty::Dyn(_, args) = of {
                    let known = args
                        .iter()
                        .filter_map(|a| crate::projected::what_is_said(*a));
                    same.extend(
                        known.map(|(own, is)| (crate::projected::following(param, own), is)),
                    );
                }
                bounds.push((param, of));
                // `trait Scalar: Add<Output = Self>`
                let numeric = crate::traits::NUMERIC;
                if of != numeric && sigs.lineage(of).contains(&numeric) {
                    bounds.push((param, numeric));
                }
            }
        }
        let is_fn = f.kind == Kind::Fn;
        let ret = if is_fn {
            sigs.resolve_type(crate::defs::written_type(&f.kids[1]), module, &generics)
        } else {
            Ty::Unit
        };
        let mut effects = Vec::new();
        if is_fn {
            effects.extend(f.kids[2].kids.iter().map(|e| e.val.as_str()));
        }
        if is_fn && f.val == "main" {
            effects.push("io");
        }
        Cx {
            f,
            module,
            generics,
            bounds,
            same,
            promises: Vec::new(),
            effects,
            reported: Vec::new(),
            ret,
            path: Vec::new(),
            vars: Vec::new(),
            scope: Vec::new(),
            infer: Vec::new(),
            never: Vec::new(),
            open: Vec::new(),
            flow: Flow {
                moved: Vec::new(),
                renewed: Vec::new(),
                reachable: true,
            },
            loops: Vec::new(),
            held: Vec::new(),
            takers: Vec::new(),
            giving: None,
            peeled: None,
            log: Vec::new(),
            outside: 0,
            acts: false,
            label: "",
            lends: false,
            looks_around: false,
            closures: HashSet::new(),
            scopes: Vec::new(),
            in_scope: false,
            lambda_mark: 0,
            lent_objects: HashSet::new(),
            type_args: None,
            read_from: Vec::new(),
            open_slots: Vec::new(),
            doubts: Vec::new(),
            demands: Vec::new(),
            readings: Vec::new(),
            has_kinds: false,
            mixes: false,
            read: Vec::new(),
            made: Vec::new(),
            unkinded: Vec::new(),
            leaving: Vec::new(),
            lent: Vec::new(),
            lent_to_call: Vec::new(),
            chains: HashMap::new(),
            calls_for_each: false,
            unseen: false,
            has_unseen: false,
            has_values: false,
            changed_by: Vec::new(),
            has_counts: false,
            used_by_call: Vec::new(),
            called: None,
            is_of_library: false,
            origins: HashMap::new(),
            cursors: HashSet::new(),
            part_cursors: HashSet::new(),
            parts: HashSet::new(),
            come_to: HashSet::new(),
            copied: HashSet::new(),
            taken_over: HashSet::new(),
            params: if is_fn { f.kids[0].kids.len() } else { 0 },
        }
    }

    /// The place that a path leads to from a variable, as the program names it.
    pub(super) fn named(&self, var: usize, path: &str) -> String {
        match path {
            "" => self.vars[var].name.to_string(),
            path => format!("{}.{path}", self.vars[var].name),
        }
    }

    /// The path of the current node.
    pub(super) fn path_str(&self) -> String {
        let mut out = self.f.val.clone();
        for (kind, i) in &self.path {
            out.push('/');
            out.push_str(&child_label(*kind, *i));
        }
        out
    }

    /// The path of any node of the function, found by looking for it.
    pub(super) fn path_of(&self, node: &Node) -> Option<String> {
        fn go(at: &Node, node: &Node, path: &str) -> Option<String> {
            if std::ptr::eq(at, node) {
                return Some(path.to_string());
            }
            at.kids
                .iter()
                .enumerate()
                .find_map(|(i, k)| go(k, node, &format!("{path}/{}", child_label(at.kind, i))))
        }
        go(self.f, node, &self.f.val)
    }

    pub(super) fn lookup(&self, name: &str) -> Option<usize> {
        self.scope
            .iter()
            .rev()
            .copied()
            .find(|&v| self.vars[v].name == name)
    }

    /// The variables that an expression mentions, by the names they have at this point.
    pub(super) fn mentioned_in(&self, n: &Node) -> Vec<usize> {
        let mut found = Vec::new();
        for &var in self.scope.iter().rev() {
            let name = self.vars[var].name;
            let is_hidden = |v: &usize| self.vars[*v].name == name;
            if !found.iter().any(is_hidden) && mentions(n, &[name]) {
                found.push(var);
            }
        }
        found.reverse();
        found
    }

    /// The function a name calls when it is a variable that holds one.
    pub(super) fn callable(&self, name: &str) -> Option<(usize, Ty)> {
        let var = self.lookup(name)?;
        // One that is only looked at, as in `all.map(|f| f(1))`, is called all the same.
        let ty = self.resolve(self.vars[var].ty?).target();
        let ty = self.resolve(ty);
        matches!(ty.called_once().unwrap_or(ty), Ty::Fn(..)).then_some((var, ty))
    }

    /// Whether an expression is a lambda, or a variable with one that uses something from
    /// around it.
    pub(super) fn is_lambda(&self, n: &Node) -> bool {
        let n = if n.kind == Kind::Ref { &n.kids[0] } else { n };
        n.kind == Kind::Lambda
            || n.kind == Kind::Var
                && !self.closures.is_empty()
                && self
                    .lookup(&n.val)
                    .is_some_and(|v| self.closures.contains(&v))
    }

    /// Declares a parameter of the function or of a lambda.
    pub(super) fn declare_param(&mut self, var: Var<'a>) {
        self.note_object(var.ty);
        self.declare(var);
    }

    /// Notes that the next variable, of type `ty`, can be made of a value of a known type.
    pub(super) fn note_object(&mut self, ty: Option<Ty>) {
        if matches!(ty, Some(Ty::Ref(Ty::Dyn(..), true))) {
            self.lent_objects.insert(self.vars.len());
        }
    }

    /// Whether a place is all of such a variable.
    pub(super) fn is_lent_object(&self, looked: &Looked) -> bool {
        looked
            .var_and_path()
            .is_some_and(|(var, path)| path.is_empty() && self.lent_objects.contains(&var))
    }

    pub(super) fn declare(&mut self, mut var: Var<'a>) {
        // It can have the name of what it looks into, which is meant up to here.
        let of = var.lender.and_then(root).and_then(|name| self.lookup(name));
        var.of = of.map(|of| self.vars[of].of.unwrap_or(of));
        if var.name != "_" {
            self.scope.push(self.vars.len());
        }
        self.vars.push(var);
    }

    /// Whether an expression is a place whose value cannot be taken out of it: an element,
    /// or part of something that is borrowed.
    pub(super) fn is_lent(&self, n: &Node) -> bool {
        match n.kind {
            Kind::Index => true,
            Kind::Field => self.is_lent(&n.kids[0]),
            Kind::Var => {
                let root = n.val.split('.').next().unwrap_or(&n.val);
                let ty = self.lookup(root).and_then(|v| self.vars[v].ty);
                matches!(ty, Some(Ty::Ref(..)))
            }
            _ => false,
        }
    }

    /// The names of the variables in scope.
    pub(super) fn names(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.scope.iter().map(|&v| self.vars[v].name)
    }

    /// Notes that a value is used which may stem from before the current round of
    /// the loops around this point.
    pub(super) fn note_use(&mut self, var: usize, path: &str) {
        for (depth, l) in self.loops.iter_mut().enumerate() {
            if var < l.vars && !self.flow.renewed.contains(&(var, depth)) {
                l.uses.push((var, path.to_string()));
            }
        }
    }

    /// Notes that a variable got a new value.
    pub(super) fn note_renewed(&mut self, var: usize) {
        for (depth, l) in self.loops.iter().enumerate() {
            if var < l.vars && !self.flow.renewed.contains(&(var, depth)) {
                self.flow.renewed.push((var, depth));
            }
        }
    }

    // ---- what the operands of an expression do to variables ------------------

    /// A place in the log, to ask later what happened since.
    pub(super) fn mark(&self) -> usize {
        self.log.len()
    }

    pub(super) fn note_look(&mut self, var: usize, path: &str) {
        self.log.push(Access {
            var,
            path: path.to_string(),
            write: false,
            taker: None,
        });
    }

    pub(super) fn note_write(&mut self, var: usize, path: &str, taker: Option<usize>) {
        self.log.push(Access {
            var,
            path: path.to_string(),
            write: true,
            taker,
        });
    }

    /// What happened between two marks.
    pub(super) fn logged(&self, marks: std::ops::Range<usize>) -> Vec<Access> {
        self.log[marks].to_vec()
    }

    /// Whether part of a variable was changed or taken between two marks. A taker that is
    /// in the way comes to only look, if it can.
    pub(super) fn was_changed(
        &mut self,
        marks: std::ops::Range<usize>,
        var: usize,
        path: &str,
    ) -> bool {
        let writes: Vec<Option<usize>> = self.log[marks]
            .iter()
            .filter(|a| a.write && a.var == var && overlap(&a.path, path))
            .map(|a| a.taker)
            .collect();
        writes.into_iter().any(|t| !self.look_instead(t))
    }

    // ---- loops and arms that take a variable apart --------------------------

    pub(super) fn new_taker(&mut self, from: &'a Node) -> usize {
        self.takers.push(Taker {
            from,
            binds: Vec::new(),
            notes: Vec::new(),
            moved_on: Vec::new(),
            is_stale: false,
            looks: false,
        });
        self.takers.len() - 1
    }

    /// What the loop or the arm takes apart that a variable comes from.
    pub(super) fn taken_from(&self, var: usize) -> Option<&'a Node> {
        self.vars[var].taker.map(|t| self.takers[t].from)
    }

    /// Notes that a taker binds a variable.
    pub(super) fn bound_by(&mut self, taker: usize, var: usize) {
        self.vars[var].taker = Some(taker);
        let t = &mut self.takers[taker];
        t.binds.push(var);
        // What can be changed is a value of its own, not a look at one.
        t.is_stale |= self.vars[var].mutable;
    }

    /// Notes that `node` has the type of something with one owner that a taker finds.
    pub(super) fn found_by(&mut self, taker: usize, node: &'a Node) {
        self.takers[taker].notes.push(node);
    }

    /// Notes that a value left a variable, for a taker or for good.
    pub(super) fn note_moved(&mut self, moved: Moved<'a>) {
        if let Some(t) = self.vars[moved.var].taker {
            self.takers[t].moved_on.push(moved.taker);
        }
        self.flow.moved.push(moved);
    }

    /// Whether the value is away: a taker that only looks left it in its place.
    pub(super) fn is_away(&self, m: &Moved<'_>) -> bool {
        m.taker.is_none_or(|t| !self.takers[t].looks)
    }

    fn can_look(&self, taker: usize) -> bool {
        let t = &self.takers[taker];
        let stays = |m: &Option<usize>| m.is_some_and(|m| self.can_look(m));
        t.looks || (!t.is_stale && t.moved_on.iter().all(stays))
    }

    /// Lets the taker of a value only look at it. False when it cannot, or when there
    /// is none.
    pub(super) fn look_instead(&mut self, taker: Option<usize>) -> bool {
        let Some(taker) = taker.filter(|t| self.can_look(*t)) else {
            return false;
        };
        let t = &mut self.takers[taker];
        if std::mem::replace(&mut t.looks, true) {
            return true;
        }
        let (from, binds) = (t.from, std::mem::take(&mut t.binds));
        let notes = std::mem::take(&mut t.notes);
        let inner = std::mem::take(&mut t.moved_on);
        for var in binds {
            if let Some(ty) = self.vars[var].ty {
                self.vars[var].ty = Some(Ty::Ref(self.resolve(ty).leak(), false));
                self.vars[var].lender = Some(from);
            }
        }
        for node in notes {
            match node.ty.get() {
                Some(Ty::Ref(..)) | None => {}
                Some(ty) => self.note(node, Ty::Ref(self.resolve(ty).leak(), false)),
            }
        }
        for t in inner {
            self.look_instead(t);
        }
        true
    }

    /// Whether what looks into a variable still does after this point.
    pub(super) fn is_needed(&self, h: &Held<'a>) -> bool {
        let Some(names) = &h.names else {
            return true;
        };
        let start = self.path[..h.depth]
            .iter()
            .fold(self.f, |n, (_, i)| &n.kids[*i]);
        if h.is_part {
            let last = names
                .iter()
                .filter_map(|n| last_use(&start.kids, h.since, n));
            return last.max() >= self.path.get(h.depth).map(|(_, at)| *at);
        }
        is_used_later(start, h.since, &self.path[h.depth..], names.clone())
    }

    /// Whether it looks into this part of a variable or into something around it. A variable
    /// that stands for one place after the other is in nobody's way in those that it has not
    /// come to yet.
    pub(super) fn looks_into(&self, h: &Held<'a>, var: usize, path: &str) -> bool {
        if h.var == var && overlap(&h.path, path) {
            return true;
        }
        let Some((cursor, also)) = &h.cursor else {
            return false;
        };
        also.contains(&var)
            && (self.come_to.contains(&(*cursor, var))
                || self.comes_back(h.depth, self.vars[*cursor].name))
    }

    /// Whether a loop around this point, below the node at `depth`, assigns to the variable.
    fn comes_back(&self, depth: usize, name: &str) -> bool {
        fn assigns(n: &Node, name: &str) -> bool {
            n.kind == Kind::Assign && n.val == name || n.kids.iter().any(|k| assigns(k, name))
        }
        let mut n = self.f;
        for (level, (_, at)) in self.path.iter().enumerate() {
            // What a `for` goes through is worked out once.
            let is_loop = match n.kind {
                Kind::While | Kind::Loop => true,
                Kind::ForEach | Kind::ForRange | Kind::ForThrough => at + 1 == n.kids.len(),
                _ => false,
            };
            if level > depth && is_loop && assigns(n, name) {
                return true;
            }
            n = &n.kids[*at];
        }
        false
    }

    /// Notes that a variable stands for one of the places lent since `since` from here on.
    pub(super) fn note_come_to(&mut self, cursor: usize, since: usize) {
        let mut into: Vec<usize> = self.lent[since..].iter().map(|(v, ..)| *v).collect();
        while let Some(var) = into.pop() {
            if self.come_to.insert((cursor, var)) {
                into.extend(self.origins.get(&var).into_iter().flatten());
                let further = self.come_to.iter().filter(|(of, _)| *of == var);
                into.extend(further.map(|(_, place)| *place));
            }
        }
    }

    /// Whether this point is inside of the loop or the arm, and what that binds is used
    /// after it.
    pub(super) fn is_inside(&self, taker: Option<usize>) -> bool {
        let mut holds = self.held.iter().filter(|h| h.taker == taker);
        taker.is_some() && holds.any(|h| self.is_needed(h))
    }

    /// Whether something looks into the part of a list that this variable stands for, other than
    /// one that has parts of its own.
    pub(super) fn is_part_in_use(&self, var: usize) -> bool {
        self.held.iter().any(|h| {
            let has_own = matches!(&h.cursor, Some((of, _)) if self.part_cursors.contains(of));
            !has_own
                && self.looks_into(h, var, "")
                && h.taker.is_none_or(|t| self.takers[t].looks)
                && self.is_needed(h)
        })
    }

    /// What looks into a variable at this point.
    pub(super) fn holder(&self, var: usize, path: &str) -> Option<&Held<'a>> {
        self.held.iter().find(|h| {
            self.looks_into(h, var, path)
                && h.taker.is_none_or(|t| self.takers[t].looks)
                && self.is_needed(h)
        })
    }

    /// Notes that a variable changes: who takes it apart cannot come to only look, unless
    /// it is done with what it found.
    pub(super) fn note_change(&mut self, var: usize, path: &str) {
        let stale: Vec<usize> = self
            .held
            .iter()
            .filter(|h| self.looks_into(h, var, path) && self.is_needed(h))
            .filter_map(|h| h.taker)
            .collect();
        for t in stale {
            self.takers[t].is_stale = true;
        }
    }

    /// A value cannot flow to here.
    pub(super) fn stop(&mut self) {
        self.flow.reachable = false;
    }

    // ---- types ------------------------------------------------------------

    /// A type to be worked out.
    pub(super) fn fresh(&mut self) -> Ty {
        self.infer.push(None);
        Ty::Infer(self.infer.len() as u32 - 1)
    }

    /// The type of an expression that never yields a value: any type at all.
    pub(super) fn fresh_never(&mut self) -> Ty {
        self.never.push(self.infer.len() as u32);
        self.fresh()
    }

    pub(super) fn is_never(&self, i: u32) -> bool {
        self.never.contains(&i)
    }

    /// The type with everything known about it filled in.
    pub(super) fn resolve(&self, ty: Ty) -> Ty {
        if !ty.is_open() {
            return ty;
        }
        ty.map(&mut |t| match t {
            Ty::Infer(i) | Ty::Unkinded(i) => self.infer[i as usize].map(|t| self.resolve(t)),
            _ => None,
        })
    }

    /// Makes two types the same if they can be.
    pub(super) fn unify(&mut self, a: Ty, b: Ty) -> bool {
        let open = [a, b];
        let (mut a, mut b) = (self.resolve(a), self.resolve(b));
        if a == b {
            return true;
        }
        if !self.same.is_empty() {
            let said = |t: Ty| Some(self.same.iter().find(|(of, _)| *of == t)?.1);
            (a, b) = (a.map(&mut |t| said(t)), b.map(&mut |t| said(t)));
            if a == b {
                return true;
            }
        }
        if let Some(fits) = self.say_unkinded(a, b) {
            return fits;
        }
        if a.is_whole() && b.is_whole() {
            // What was taken for an `i64` so far may be a number of another kind.
            let kind = a.with_whole(b);
            for ty in open {
                self.say_kind(ty, kind);
            }
            return true;
        }
        let all = |cx: &mut Self, x: &[Ty], y: &[Ty]| {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| cx.unify(*x, *y))
        };
        match (a, b) {
            (Ty::Infer(i), t) | (t, Ty::Infer(i)) => {
                if t.any(&mut |part| part == Ty::Infer(i)) {
                    return false;
                }
                self.infer[i as usize] = Some(t);
                true
            }
            (Ty::Vec(x), Ty::Vec(y)) => self.unify(*x, *y),
            (Ty::Named(n, x), Ty::Named(m, y)) | (Ty::Dyn(n, x), Ty::Dyn(m, y)) => {
                n == m && all(self, x, y)
            }
            (Ty::Fn(x, r), Ty::Fn(y, s)) => all(self, x, y) && self.unify(*r, *s),
            (Ty::Ref(x, m), Ty::Ref(y, k)) | (Ty::Slice(x, m), Ty::Slice(y, k)) => {
                m == k && self.unify(*x, *y)
            }
            (Ty::Arr(x, n), Ty::Arr(y, k)) => n == k && self.unify(*x, *y),
            _ => false,
        }
    }

    /// Notes of what kind the numbers of a type are that is not known by its name. What was taken
    /// for a length is one of the kind that a program wrote beside it, as with an operator:
    /// `text.find('x').unwrap_or(usize::MAX)`.
    fn say_kind(&mut self, ty: Ty, kind: Ty) {
        let mut ty = ty;
        while let Ty::Infer(i) = ty {
            match self.infer[i as usize] {
                Some(known @ (Ty::I64 | LEN)) if known.with_whole(kind) == kind => {
                    self.infer[i as usize] = Some(kind);
                    return;
                }
                Some(next) => ty = next,
                None => return,
            }
        }
    }

    /// Whether the value `n` of type `got` can go where a `want` is called for. A character
    /// is a number as well.
    pub(super) fn takes(&mut self, n: &'a Node, want: Ty, got: Ty) -> bool {
        if self.unify(want, got) {
            return true;
        }
        // A plain function will do where one is called for that runs only once.
        let once = self.resolve(want).called_once();
        if let (Some(function), Ty::Fn(..)) = (once, self.resolve(got)) {
            let fits = self.unify(function, got);
            self.note(n, want);
            return fits;
        }
        // That a borrowed list has to be copied is said when its value is taken.
        if let (Ty::Vec(a), Ty::Slice(b, _)) = (self.resolve(want), self.resolve(got)) {
            return self.unify(*a, *b);
        }
        let want = self.resolve(want);
        let got = self.resolve(got);
        let is_number = want.is_whole() && got == Ty::Char;
        if is_number {
            self.note(n, want);
        }
        is_number || becomes_error(want, got)
    }

    /// Notes the type of a node; one that is not complete yet is noted again at
    /// the end.
    pub(super) fn note(&mut self, n: &'a Node, ty: Ty) {
        let ty = self.resolve(ty);
        // That it is behind a handle was found out when it was looked at.
        if n.ty
            .behind()
            .is_some_and(|(_, value)| self.resolve(value) == ty)
        {
            return;
        }
        n.ty.set(ty);
        if ty.is_open() {
            self.open.push(n);
        }
    }

    /// Notes what a name refers to.
    pub(super) fn note_target(&mut self, n: &'a Node, full: &str, args: &[Ty]) {
        let args: Vec<Ty> = args.iter().map(|t| self.resolve(*t)).collect();
        let target = Ty::with_args(full, &args);
        n.target.set(target);
        if target.is_open() {
            self.open.push(n);
        }
    }
}
