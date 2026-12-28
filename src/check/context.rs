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
}

/// A value that is no longer in its variable, or in part of it.
#[derive(Clone)]
pub(super) struct Moved<'a> {
    pub(super) var: usize,
    /// The fields after the variable, empty for all of it.
    pub(super) path: String,
    /// The expression that took it.
    pub(super) by: &'a Node,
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
            .any(|x| x.var == m.var && x.path == m.path)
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
    pub(super) mutable: bool,
    pub(super) by: &'static str,
}

/// One use of a variable that matters to a borrow made in the same expression.
#[derive(Clone, Copy)]
pub(super) struct Access {
    pub(super) var: usize,
    pub(super) write: bool,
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
    pub(super) log: Vec<Access>,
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
