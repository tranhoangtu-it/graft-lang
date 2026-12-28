//! What the checker knows at one point of a function: the variables in scope, the
//! types worked out so far, which values have been moved away and which are
//! borrowed by an enclosing loop or match.

use crate::ast::{child_label, Kind, Node};
use crate::defs::Signatures;
use crate::types::Ty;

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
    /// The loop or the arm that took its value out of another variable.
    pub(super) taker: Option<usize>,
}

/// A loop or an arm of a `match` that takes a variable apart. It does so because it
/// may; when the variable turns out to be needed later, and nothing it bound was moved
/// on for good, it only looks instead.
pub(super) struct Taker<'a> {
    /// What it takes apart.
    from: &'a Node,
    /// The owning variables it binds, each with the node that notes its type.
    binds: Vec<(usize, &'a Node)>,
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
    /// How many variables there were before the loop.
    pub(super) vars: usize,
    pub(super) breaks: Vec<Flow<'a>>,
    pub(super) continues: Vec<Flow<'a>>,
    /// Uses of what a variable held when a round of the loop began.
    pub(super) uses: Vec<(usize, String)>,
}

/// A variable that a loop or a match around the current point looks into.
pub(super) struct Held {
    pub(super) var: usize,
    /// The fields after the variable: only that part of it is looked into.
    pub(super) path: String,
    pub(super) mutable: bool,
    pub(super) by: &'static str,
    /// Set for one that takes the variable apart. It is in nobody's way unless it
    /// comes to only look.
    pub(super) taker: Option<usize>,
}

impl Held {
    /// Whether it looks into this part of a variable or into something around it.
    pub(super) fn has(&self, var: usize, path: &str) -> bool {
        self.var == var && overlap(&self.path, path)
    }
}

/// One use of a variable that matters to a borrow made in the same expression.
#[derive(Clone, Copy)]
pub(super) struct Access {
    var: usize,
    write: bool,
    /// The loop or the arm that takes the variable apart.
    taker: Option<usize>,
}

/// Whether one field path lies on the way to the other, or they are the same.
pub(super) fn overlap(a: &str, b: &str) -> bool {
    let within = |outer: &str, inner: &str| {
        outer.is_empty()
            || inner
                .strip_prefix(outer)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    };
    within(a, b) || within(b, a)
}

pub(super) struct Cx<'a> {
    pub(super) f: &'a Node,
    pub(super) module: &'a str,
    pub(super) generics: Vec<&'static str>,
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
    infer: Vec<Option<Ty>>,
    /// The types of expressions that never yield a value.
    never: Vec<u32>,
    /// Nodes noted with a type that was not complete at the time.
    pub(super) open: Vec<&'a Node>,
    pub(super) flow: Flow<'a>,
    pub(super) loops: Vec<Loop<'a>>,
    pub(super) held: Vec<Held>,
    takers: Vec<Taker<'a>>,
    /// The value a place is about to give away.
    pub(super) giving: Option<&'a Node>,
    log: Vec<Access>,
}

impl<'a> Cx<'a> {
    pub(super) fn new(f: &'a Node, sigs: &Signatures) -> Cx<'a> {
        let module = crate::defs::module_of(&f.val);
        let generics = crate::defs::generic_names(f);
        let is_fn = f.kind == Kind::Fn;
        let ret = if is_fn {
            sigs.resolve_type(crate::defs::written_type(&f.kids[1]), module, &generics)
        } else {
            Ty::Unit
        };
        let effects = if is_fn {
            f.kids[2].kids.iter().map(|e| e.val.as_str()).collect()
        } else {
            Vec::new()
        };
        Cx {
            f,
            module,
            generics,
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
            log: Vec::new(),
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

    /// The function a name calls when it is a variable that holds one.
    pub(super) fn callable(&self, name: &str) -> Option<(usize, Ty)> {
        let var = self.lookup(name)?;
        let ty = self.resolve(self.vars[var].ty?);
        matches!(ty, Ty::Fn(..)).then_some((var, ty))
    }

    pub(super) fn declare(&mut self, var: Var<'a>) {
        if var.name != "_" {
            self.scope.push(self.vars.len());
        }
        self.vars.push(var);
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

    pub(super) fn note_look(&mut self, var: usize) {
        self.log.push(Access {
            var,
            write: false,
            taker: None,
        });
    }

    pub(super) fn note_write(&mut self, var: usize, taker: Option<usize>) {
        self.log.push(Access {
            var,
            write: true,
            taker,
        });
    }

    /// Whether a variable was changed or taken between two marks. A taker that is in the
    /// way comes to only look, if it can.
    pub(super) fn was_changed(&mut self, marks: std::ops::Range<usize>, var: usize) -> bool {
        let writes: Vec<Option<usize>> = self.log[marks]
            .iter()
            .filter(|a| a.write && a.var == var)
            .map(|a| a.taker)
            .collect();
        writes.into_iter().any(|t| !self.look_instead(t))
    }

    // ---- loops and arms that take a variable apart --------------------------

    pub(super) fn new_taker(&mut self, from: &'a Node) -> usize {
        self.takers.push(Taker {
            from,
            binds: Vec::new(),
            moved_on: Vec::new(),
            is_stale: false,
            looks: false,
        });
        self.takers.len() - 1
    }

    /// Notes that a taker binds a variable, whose type `node` notes.
    pub(super) fn bound_by(&mut self, taker: usize, var: usize, node: &'a Node) {
        self.vars[var].taker = Some(taker);
        self.takers[taker].binds.push((var, node));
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
        let inner = std::mem::take(&mut t.moved_on);
        for (var, node) in binds {
            if let Some(ty) = self.vars[var].ty {
                let seen = Ty::Ref(self.resolve(ty).leak(), false);
                self.vars[var].ty = Some(seen);
                self.vars[var].lender = Some(from);
                self.note(node, seen);
            }
        }
        for t in inner {
            self.look_instead(t);
        }
        true
    }

    /// Whether this point is inside of the loop or the arm.
    pub(super) fn is_inside(&self, taker: Option<usize>) -> bool {
        taker.is_some() && self.held.iter().any(|h| h.taker == taker)
    }

    /// The loop or the match around this point that looks into a variable.
    pub(super) fn holder(&self, var: usize, path: &str) -> Option<&Held> {
        self.held
            .iter()
            .find(|h| h.has(var, path) && h.taker.is_none_or(|t| self.takers[t].looks))
    }

    /// Notes that a variable changes: who takes it apart cannot come to only look.
    pub(super) fn note_change(&mut self, var: usize, path: &str) {
        for t in self.held.iter().filter(|h| h.has(var, path)) {
            if let Some(t) = t.taker {
                self.takers[t].is_stale = true;
            }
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
            Ty::Infer(i) => self.infer[i as usize].map(|t| self.resolve(t)),
            _ => None,
        })
    }

    /// Makes two types the same if they can be.
    pub(super) fn unify(&mut self, a: Ty, b: Ty) -> bool {
        let (a, b) = (self.resolve(a), self.resolve(b));
        if a == b {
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
            (Ty::Named(n, x), Ty::Named(m, y)) => n == m && all(self, x, y),
            (Ty::Fn(x, r), Ty::Fn(y, s)) => all(self, x, y) && self.unify(*r, *s),
            (Ty::Ref(x, m), Ty::Ref(y, k)) | (Ty::Slice(x, m), Ty::Slice(y, k)) => {
                m == k && self.unify(*x, *y)
            }
            (Ty::Arr(x, n), Ty::Arr(y, k)) => n == k && self.unify(*x, *y),
            _ => false,
        }
    }

    /// Notes the type of a node; one that is not complete yet is noted again at
    /// the end.
    pub(super) fn note(&mut self, n: &'a Node, ty: Ty) {
        let ty = self.resolve(ty);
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
