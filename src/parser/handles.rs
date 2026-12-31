//! `*x`, and the names Rust has for what threads share. For a borrowed variable there is
//! nothing a `*` could say, since that stands for the value anyway, so it is left out. But
//! `let a = held;` hands on a lock that is held and `let a = *held;` copies what it keeps
//! from others. So a function that has to do with such values keeps the stars before names
//! and calls.

use crate::ast::{Kind, Node};
use crate::inherent::is_of_numbers;
use crate::lexer::T;
use crate::types::{Ty, Whole};

use super::{habits, Parser, R};

/// Functions that give a value which leads to another one.
const GIVES: [&str; 18] = [
    ".lock",
    ".try_lock",
    ".read",
    ".try_read",
    ".write",
    ".try_write",
    ".wait",
    ".wait_while",
    ".wait_timeout",
    ".wait_timeout_while",
    ".upgrade",
    ".get_mut",
    ".borrow",
    ".borrow_mut",
    ".try_borrow",
    ".try_borrow_mut",
    "arc::new",
    "arc::try_unwrap",
];

/// What can be imported by its last name and is called by that.
const IMPORTED: [(&str, &str); 7] = [
    ("spawn", "thread::spawn"),
    ("scope", "thread::scope"),
    ("yield_now", "thread::yield_now"),
    ("available_parallelism", "thread::available_parallelism"),
    ("channel", "mpsc::channel"),
    ("sync_channel", "mpsc::sync_channel"),
    ("swap", "exchange"),
];

/// Whether a word of a file is a type whose value changes although it is only lent.
pub(super) fn is_cell(word: &str) -> bool {
    let types = ["Cell", "Mutex", "RwLock", "cell", "mutex", "rwlock"];
    word.ends_with(['l', 'x', 'k']) && types.iter().any(|t| word.ends_with(t))
}

/// Whether a word of a file can mean that there is such a value. One too many does no harm.
pub(super) fn is_hint(word: &str) -> bool {
    let ends = [
        "lock",
        "read",
        "write",
        "upgrade",
        "Arc",
        "arc",
        "uard",
        "RefCell",
        "refcell",
        "borrow",
        "borrow_mut",
    ];
    word.ends_with(['k', 'd', 'e', 'c', 'l', 'w', 't']) && ends.iter().any(|e| word.ends_with(e))
}

/// Whether a word of a file says that it is not all the same whether several owners share a
/// value or each has one of its own: it changes, or somebody asks who shares it.
fn is_shared_by(word: &str) -> bool {
    let last = word.rsplit("::").next().unwrap_or(word);
    let asks = [
        "ptr_eq",
        "strong_count",
        "weak_count",
        "downgrade",
        "try_unwrap",
        "get_mut",
        "make_mut",
        "as_ptr",
    ];
    let is_atomic = last.starts_with("Atomic") || word.contains("Atomic");
    matches!(
        last,
        "RefCell" | "Weak" | "Mutex" | "RwLock" | "OnceCell" | "OnceLock"
    ) || is_atomic
        || matches!(
            word,
            "Cell" | "Cell::new" | "std::cell::Cell" | "cell::Cell"
        )
        || word.contains("Rc::") && asks.contains(&last)
}

/// Reads `Rc` as `Arc` in a file where sharing makes a difference. Anywhere else a copy is as
/// good, and the value stands for itself.
pub(super) fn share(toks: &mut [crate::lexer::Token]) {
    let declares_one = toks.windows(2).any(|w| {
        matches!(w[0].t, T::Struct | T::Enum)
            && matches!(&w[1].t, T::Ident(n) if n == "Rc" || n == "Cell")
    });
    let is_rc =
        |t: &T| matches!(t, T::Ident(w) if w == "Rc" || w.contains("Rc::") || w.ends_with("::Rc"));
    if declares_one || !toks.iter().any(|t| is_rc(&t.t)) {
        return;
    }
    let shares = |t: &T| matches!(t, T::Ident(w) if is_shared_by(w));
    // What happens at the end of a value happens once, when its last owner is gone, and a
    // `clone` of its own does not run for one more owner.
    let has_end = |w: &[crate::lexer::Token]| {
        let is_one = |n: &str| matches!(n.rsplit("::").next(), Some("Drop" | "Clone"));
        w[1].t == T::For && matches!(&w[0].t, T::Ident(n) if is_one(n))
    };
    if !toks.iter().any(|t| shares(&t.t)) && !toks.windows(2).any(has_end) {
        return;
    }
    for t in toks {
        let T::Ident(word) = &mut t.t else {
            continue;
        };
        let parts: Vec<&str> = word.split("::").collect();
        if !parts.contains(&"Rc") {
            continue;
        }
        let of_arc = |p: &str| match p {
            "Rc" => "Arc".to_string(),
            "rc" => "sync".to_string(),
            p => p.to_string(),
        };
        let parts: Vec<String> = parts.into_iter().map(of_arc).collect();
        *word = parts.join("::");
    }
}

/// Whether an expression is a `*` with what it stands before.
pub(super) fn is_star(n: &Node) -> bool {
    n.kind == Kind::Unary && n.val == "*"
}

/// The operand without a `*`, for a place where the value is meant in any case.
pub(super) fn unstarred(mut n: Node) -> Node {
    while is_star(&n) {
        n = n.kids.swap_remove(0);
    }
    n
}

/// Whether a function has to do with values that lead to others.
pub(super) fn has_handles(n: &Node) -> bool {
    let is_handle = |t: Ty| t.any(&mut |t| t.behind().is_some());
    let is_stream = |n: &Node| matches!(n.val.trim_start_matches("std::"), "stdin" | "stdout");
    match n.kind {
        // `stdin().lock()` gives the input itself.
        Kind::Call if n.val == ".lock" && is_stream(&n.kids[0]) => false,
        Kind::Call => GIVES.contains(&n.val.as_str()) || n.kids.iter().any(has_handles),
        Kind::Type => n.ty.get().is_some_and(is_handle),
        _ => n.kids.iter().any(has_handles),
    }
}

pub(super) fn has_star(n: &Node) -> bool {
    is_star(n) || n.kids.iter().any(has_star)
}

/// Whether the child `at` of `n` is a value that gets another place than it had: there `*x` is a
/// copy, and `x` alone can be another name for what it stands for.
fn is_kept(n: &Node, at: usize) -> bool {
    match n.kind {
        Kind::Let | Kind::LetMut | Kind::LetTuple => at == 1,
        Kind::Assign | Kind::FieldInit | Kind::ArrayRepeat | Kind::Return | Kind::Break => at == 0,
        Kind::Block => at + 1 == n.kids.len(),
        // What is added by a `+=` stays where it is.
        Kind::AssignIndex => at + 1 == n.kids.len() && n.val.is_empty(),
        Kind::ArrayLit => true,
        // `(*x).sin()` is not the `sin` of a trait, see `star_counts`.
        Kind::Call if at == 0 && n.val.strip_prefix('.').is_some_and(is_of_numbers) => true,
        // With an own `some` in the program that of the library is `option::some`.
        Kind::Call => {
            let last = n.val.rsplit("::").next().unwrap_or(&n.val);
            at > 0 && n.val.starts_with('.') || matches!(last, "some" | "ok" | "err")
        }
        _ => false,
    }
}

/// Leaves out the stars of a function where they make no difference.
pub(super) fn settle_stars(function: &mut Node) {
    fn without(n: &mut Node) {
        // Without a star before it the variable stands for one place after the other, and this
        // changes what is there.
        let has_star = n.kind == Kind::AssignIndex && is_star(&n.kids[0]);
        for at in 0..n.kids.len() {
            let stays = is_kept(n, at);
            let k = &mut n.kids[at];
            if is_star(k) && !(stays && k.kids[0].kind == Kind::Var) {
                let inner = std::mem::replace(k, Node::new(Kind::Block, "", vec![]));
                *k = unstarred(inner);
            }
            without(k);
        }
        // `*count += 1;` is an assignment to the variable then.
        if has_star && n.kids[0].kind == Kind::Var {
            let span = n.span;
            let value = n.kids.pop();
            let target = n.kids.pop();
            if let (Some(target), Some(value)) = (target, value) {
                n.kind = Kind::Assign;
                let op = std::mem::replace(&mut n.val, target.val.clone());
                n.kids.push(match op.is_empty() {
                    true => value,
                    false => Node::new(Kind::Binary, op, vec![target, value]).at(span),
                });
            }
        }
    }
    if has_star(function) && !has_handles(function) {
        without(function);
    }
}

/// The kind of value in an atomic type of Rust.
fn atomic_kind(name: &str) -> Option<Ty> {
    Some(match name.strip_prefix("Atomic")? {
        "Bool" => Ty::Bool,
        "I64" | "Isize" => Ty::I64,
        "Usize" => Ty::Int(Whole::U64),
        kind => Ty::Int(Whole::of_name(&kind.to_lowercase())?),
    })
}

/// A path of Rust without what says where in its library the last parts are.
fn inside(name: &str) -> &str {
    let name = name
        .strip_prefix("std::")
        .or(name.strip_prefix("core::"))
        .unwrap_or(name);
    [
        "sync::atomic::",
        "sync::mpsc::",
        "sync::",
        "atomic::",
        "cell::",
        "rc::",
        "time::",
        "collections::hash_map::",
        "collections::btree_map::",
        "hash_map::",
        "btree_map::",
    ]
    .iter()
    .find_map(|m| name.strip_prefix(m))
    .unwrap_or(name)
}

/// How strongly an atomic step is ordered. Here all of them have one order.
fn is_order(n: &Node) -> bool {
    let last = n.val.rsplit("::").next().unwrap_or(&n.val);
    n.kind == Kind::Var
        && matches!(
            last,
            "SeqCst" | "Relaxed" | "Acquire" | "Release" | "AcqRel"
        )
        && (last.len() == n.val.len() || n.val.contains("Ordering::"))
}

/// The name of a lock that is held for the rest of a statement.
const HELD: &str = "held_here";

/// Whether an expression takes a lock: `x.lock().unwrap()`.
pub(super) fn takes_lock(n: &Node) -> bool {
    let is_lock = |n: &Node| GIVES[..6].contains(&n.val.as_str());
    let is_taken = matches!(n.val.as_str(), ".unwrap" | ".expect" | ".unwrap_or_else");
    let is_borrow = matches!(n.val.as_str(), ".borrow" | ".borrow_mut") && n.kids.len() == 1;
    n.kind == Kind::Call
        && (is_borrow || is_taken && n.kids[0].kind == Kind::Call && is_lock(&n.kids[0]))
}

/// `x.lock().unwrap().get_mut(key)`, whose place is looked for first and then changed: the
/// lock gets a name, so that it is taken once and held for all of it. Leaves that name in
/// the place of the lock, and gives the declaration.
pub(super) fn hold_lock(value: &mut Node) -> Option<Node> {
    let gives_place = [
        ".get_mut",
        ".last_mut",
        ".first_mut",
        ".front_mut",
        ".back_mut",
        ".iter_mut",
    ];
    let mut n = value;
    while n.kind == Kind::Call && !n.kids.is_empty() {
        if gives_place.contains(&n.val.as_str()) && takes_lock(&n.kids[0]) {
            let span = n.kids[0].span;
            let name = Node::new(Kind::Var, HELD, vec![]).at(span);
            let lock = std::mem::replace(&mut n.kids[0], name);
            let ty = Node::new(Kind::Type, "_", vec![]).at(span);
            return Some(Node::new(Kind::LetMut, HELD, vec![ty, lock]).at(span));
        }
        n = &mut n.kids[0];
    }
    None
}

/// `{ let held = ..; statement }`
pub(super) fn with_lock(held: Option<Node>, statement: Node) -> Node {
    let Some(held) = held else {
        return statement;
    };
    let span = statement.span;
    let body = Node::new(Kind::Block, "", vec![held, statement]).at(span);
    let any = Node::new(Kind::Pattern, "_", vec![]).at(span);
    let arm = Node::new(Kind::Arm, "", vec![any, body]).at(span);
    let value = Node::new(Kind::Int, "0", vec![]).at(span);
    Node::new(Kind::Match, "", vec![value, arm]).at(span)
}

impl Parser {
    /// What is assigned to, without the star before a variable that stands for one place after
    /// the other: whether there was one is known.
    pub(super) fn assigned(&self, target: Node) -> Node {
        if is_star(&target) && self.cursor(&target.kids[0].val).is_some() {
            return unstarred(target);
        }
        if target.kind != Kind::StructLit {
            return target;
        }
        let parts = target.kids.iter().map(|part| Node {
            kids: part.kids.iter().map(|k| self.assigned(k.clone())).collect(),
            ..part.clone()
        });
        Node {
            kids: parts.collect(),
            ..target.clone()
        }
    }

    /// Whether the file declares a type of this name itself.
    pub(super) fn declares(&self, name: &str) -> bool {
        self.toks.windows(2).any(|w| {
            matches!(w[0].t, T::Struct | T::Enum) && matches!(&w[1].t, T::Ident(n) if n == name)
        }) || self.fields.contains_key(name)
            || self.own_types.iter().any(|own| own == name)
            || self.beside.types.iter().any(|own| own == name)
    }

    /// The type `name<args>` of Rust that threads share something by.
    pub(super) fn shared_type(&self, name: &str, args: &[Ty]) -> Option<Ty> {
        let name = inside(name);
        let name = name.strip_prefix("mpsc::").unwrap_or(name);
        let first = name.as_bytes().first()?;
        if !first.is_ascii_uppercase() && !name.starts_with("thread::") {
            return None;
        }
        let to = |own: &str| Some(Ty::with_args(own, args));
        let found = match (name, args) {
            // A function can be handed on as it is.
            ("Arc", [function @ Ty::Fn(..)]) => Some(*function),
            ("Arc", [_]) => to("arc"),
            ("Weak", [_]) => to("weak"),
            ("RefCell", [_]) => to("refcell"),
            ("Cell", [_]) => to("cell"),
            ("Ref", [_]) => to("read_guard"),
            ("RefMut", [_]) => to("write_guard"),
            ("Mutex", [_]) => to("mutex"),
            ("RwLock", [_]) => to("rwlock"),
            ("MutexGuard", [_]) => to("guard"),
            ("RwLockReadGuard", [_]) => to("read_guard"),
            ("RwLockWriteGuard", [_]) => to("write_guard"),
            ("PoisonError", [_]) => to("poisoned"),
            ("Condvar", []) => to("condvar"),
            ("Barrier", []) => to("barrier"),
            ("OnceLock" | "OnceCell", [_]) => to("once_lock"),
            ("Once", []) => Some(Ty::with_args("once_lock", &[Ty::Unit])),
            ("Sender" | "SyncSender", [_]) => to("sender"),
            ("Receiver", [_]) => to("receiver"),
            ("JoinHandle" | "thread::JoinHandle", [_]) => to("joiner"),
            ("ScopedJoinHandle" | "thread::ScopedJoinHandle", [_]) => to("joiner"),
            ("Scope" | "thread::Scope", _) => Some(Ty::Named("scope", &[])),
            // These have the same name here.
            ("RecvError" | "TryRecvError" | "RecvTimeoutError", []) => to(name),
            ("SendError" | "TrySendError", [_]) => to(name),
            // The first argument says that the map is lent as long as the entry is there.
            (_, [key, value]) if !self.beside.types.iter().any(|t| t == name) => {
                let own = match crate::defs::last_part(name) {
                    "Entry" => "std::Entry",
                    "OccupiedEntry" => "std::OccupiedEntry",
                    "VacantEntry" => "std::VacantEntry",
                    _ => return None,
                };
                Some(Ty::with_args(
                    own,
                    &[Ty::Ref(value.leak(), true), *key, *value],
                ))
            }
            (_, []) => Some(Ty::with_args("atomic", &[atomic_kind(name)?])),
            _ => None,
        };
        found.filter(|_| !self.declares(name))
    }

    /// What a call of a function of such a type, or of the modules for threads, is here.
    pub(super) fn shared_function(&self, name: &str, args: Vec<Node>) -> Result<Node, Vec<Node>> {
        let path = inside(name);
        if let Some((_, whole)) = IMPORTED
            .iter()
            .find(|(last, _)| *last == name && self.imported.contains(last))
        {
            return Ok(habits::call(whole, args));
        }
        let Some((owner, last)) = path.rsplit_once("::") else {
            return Err(args);
        };
        let own = match owner {
            "Arc" => "arc",
            "Weak" => "weak",
            "RefCell" => "refcell",
            "Cell" => "cell",
            "Mutex" => "mutex",
            "RwLock" => "rwlock",
            "Condvar" => "condvar",
            "Barrier" => "barrier",
            "OnceLock" | "OnceCell" | "Once" => "once_lock",
            "mpsc" | "thread" => owner,
            _ if atomic_kind(owner).is_some() => "atomic",
            _ => return Err(args),
        };
        if self.declares(owner) {
            return Err(args);
        }
        Ok(match (own, last, args.len()) {
            ("arc", "new", 1) if args[0].kind == Kind::Lambda => {
                let mut args = args;
                args.swap_remove(0)
            }
            ("once_lock", "new", 0) if owner == "Once" => {
                habits::call("once_lock::new::<unit>", args)
            }
            ("once_lock", "new" | "default", 0) if owner == "OnceCell" => {
                habits::call("once_lock::new_cell", args)
            }
            (_, "default", 0) => habits::call(&format!("{own}::default"), args),
            ("arc", "clone", 1) => habits::call("clone", args),
            ("thread", "sleep", 1) => habits::call("sleep", args),
            ("arc", "from", 1) => habits::call("arc::new", args),
            ("atomic", "new", 1) => {
                let kind = atomic_kind(owner).unwrap_or(Ty::I64);
                habits::call(&format!("atomic::new::<{}>", kind.name()), args)
            }
            _ => habits::call(&format!("{own}::{last}"), args),
        })
    }

    /// A function of such a type as a value, as in `.map(RefCell::new)`: a lambda that calls it.
    pub(super) fn shared_path(&self, name: &str) -> Option<Node> {
        let (owner, last) = inside(name).rsplit_once("::")?;
        let is_holder = matches!(
            owner,
            "Arc"
                | "Rc"
                | "Box"
                | "RefCell"
                | "Cell"
                | "Mutex"
                | "RwLock"
                | "Weak"
                | "OnceCell"
                | "OnceLock"
        );
        if !is_holder || self.declares(owner) {
            return None;
        }
        let is_method = matches!(last, "get" | "take" | "into_inner" | "upgrade");
        let is_function = matches!(
            last,
            "new" | "clone" | "strong_count" | "weak_count" | "downgrade" | "as_ptr"
        );
        if !is_method && !is_function {
            return None;
        }
        Some(habits::function_of(&["x"], |args| {
            if is_method {
                return habits::method(last, args, &[]);
            }
            let made = self.shared_function(name, args);
            let made = made.or_else(|args| habits::function(name, args));
            made.unwrap_or_else(|args| habits::call(name, args))
        }))
    }

    /// The arguments of a method without those that only say how an atomic step is ordered.
    pub(super) fn without_orders(args: &mut Vec<Node>) {
        let mut at = 0;
        args.retain(|a| {
            at += 1;
            at == 1 || !is_order(a)
        });
    }

    /// Notes what a `use` of the library lets stand by its last name.
    pub(super) fn note_import(&mut self, word: &str) {
        let last = word.rsplit("::").next().unwrap_or(word);
        self.imported.extend(
            IMPORTED
                .iter()
                .map(|(name, _)| *name)
                .filter(|name| *name == last),
        );
    }

    /// Whether a value is the place of an entry of a map or of what an `Option` holds, which a
    /// function of the library lends.
    fn gives_entry(&self, n: &Node) -> bool {
        const LENDS: [&str; 10] = [
            ".or_insert",
            ".or_insert_with",
            ".or_insert_with_key",
            ".or_default",
            ".modify_or_insert",
            ".modify_or_insert_with",
            ".modify_then_insert",
            ".get_or_insert",
            ".get_or_insert_with",
            ".get_or_init",
        ];
        let is_of_entry = matches!(n.val.as_str(), ".get" | ".key" | ".insert");
        n.kind == Kind::Call && (LENDS.contains(&n.val.as_str()) || self.has_entries && is_of_entry)
    }

    /// `*operand`. A borrowed variable stands for the value it borrows, so there is mostly
    /// nothing for the star to say.
    pub(super) fn star(&mut self, start: u32) -> R<Node> {
        let at = self.pos;
        self.bump()?;
        let is_twice = *self.peek() == T::Star;
        let operand = self.unary()?;
        let span = self.span(start, operand.span.end);
        // `*view.name` for a `name: &'a Name` is the `Name` that is lent there, and only a second
        // star is what that leads to.
        if self.beside.leads && !is_twice && self.is_lent_there(&operand) {
            return Ok(operand);
        }
        // `*map.entry(key).or_default()`, whose entry is there from then on.
        if self.entry_until == self.last_end {
            if !self.is_place_here(at) {
                let made = super::entries::made_entry(operand);
                return Ok(Node::new(Kind::Call, "clone", vec![made]).at(span));
            }
            // `(*map.entry(key).or_default()).max(3)`
            if self.is_handed_on(at) && *self.peek() == T::RParen && !self.is_changed_from(1) {
                return Ok(super::entries::made_entry(operand));
            }
        }
        // What a function lends is another name for a place; this is what is there.
        let is_there = self.gives_place(&operand) && !self.is_handed_on(at)
            || self.gives_entry(&operand) && !self.is_place_here(at);
        if is_there || self.is_value_of_place(&operand, at) {
            return Ok(Node::new(Kind::Call, "clone", vec![operand]).at(span));
        }
        let is_said = match operand.kind {
            _ if self.beside.leads => true,
            Kind::Var => true,
            Kind::Call => self.keeps_stars,
            _ => false,
        };
        if !is_said {
            return Ok(operand);
        }
        self.has_stars = true;
        Ok(Node::new(Kind::Unary, "*", vec![operand]).at(span))
    }
}
