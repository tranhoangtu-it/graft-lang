//! Ownership of `vec` values: which variable holds one, when it moves, and where
//! it is freed.
//!
//! A vec has exactly one owner. Binding it, assigning it, passing it to a
//! function or returning it moves it; the variable it left cannot be read until
//! it is assigned again. `len`, indexing and `&v` only look at it. Whatever a
//! variable still owns when its block ends, or when the function returns, is
//! freed there: the walk below rewrites the function with those frees, so the
//! code generator sees plain calls and nothing about ownership.
//!
//! Every path out of a branch or a loop body must leave each outer vec in the
//! same state (moved, or not), so that the frees do not depend on which path
//! ran and no flag has to be kept at run time.

use std::borrow::Cow;

use crate::ast::{child_label, Kind, Node, Span};
use crate::builtins::only_looks;
use crate::check::{stmt_returns, Signatures};
use crate::types::Ty;

/// The prelude routine that frees a vec or a string.
const FREE: &str = "__drop";

/// Whether a type spelled `name` has one owner that must free it.
fn owns(name: &str) -> bool {
    Ty::parse(name).is_some_and(Ty::is_owned)
}

/// One broken ownership rule.
pub struct Fault {
    pub code: &'static str,
    pub message: String,
    pub span: Span,
    pub path: String,
}

/// What the walk found out about one function.
pub struct Outcome {
    pub faults: Vec<Fault>,
    /// The function with the frees added.
    pub function: Node,
}

/// Whether the function handles an owned value at all. Most do not and skip the walk.
pub fn uses_owned(f: &Node, sigs: &Signatures) -> bool {
    f.kids[0].kids.iter().any(|p| owns(&p.kids[0].val)) || mentions_owned(&f.kids[3], sigs)
}

fn mentions_owned(n: &Node, sigs: &Signatures) -> bool {
    let makes_one =
        n.kind == Kind::Call && sigs.fn_types(&n.val).is_some_and(|(_, r)| r.is_owned());
    (n.kind == Kind::Type && owns(&n.val))
        || makes_one
        || n.kids.iter().any(|k| mentions_owned(k, sigs))
}

/// The function with every free it needs; borrowed as is when it owns nothing.
pub fn elaborate<'a>(f: &'a Node, sigs: &Signatures) -> Cow<'a, Node> {
    if uses_owned(f, sigs) {
        Cow::Owned(analyze(f, sigs).function)
    } else {
        Cow::Borrowed(f)
    }
}

pub fn analyze(f: &Node, sigs: &Signatures) -> Outcome {
    let params = f.kids[0]
        .kids
        .iter()
        .map(|p| {
            let owner = owns(&p.kids[0].val);
            Var {
                name: p.val.clone(),
                owner,
                live: owner,
            }
        })
        .collect();
    let mut walker = Walker {
        sigs,
        scopes: vec![params],
        faults: Vec::new(),
        path: vec![f.val.clone(), child_label(Kind::Fn, 3)],
        temps: 0,
    };
    let body = walker.block(&f.kids[3], true);
    let mut function = f.clone();
    function.kids[3] = body;
    Outcome {
        faults: walker.faults,
        function,
    }
}

struct Var {
    name: String,
    owner: bool,
    /// For an owner: it holds a vec now, rather than having given it away.
    live: bool,
}

/// Which owners hold a vec, scope by scope.
type State = Vec<Vec<bool>>;

struct Walker<'a> {
    sigs: &'a Signatures,
    /// Parameters first, then one scope per open block.
    scopes: Vec<Vec<Var>>,
    faults: Vec<Fault>,
    path: Vec<String>,
    temps: usize,
}

fn free_stmt(name: &str, span: Span) -> Node {
    let var = Node::new(Kind::Var, name, vec![]).at(span);
    let call = Node::new(Kind::Call, FREE, vec![var]).at(span);
    Node::new(Kind::ExprStmt, "", vec![call]).at(span)
}

impl Walker<'_> {
    fn fault(&mut self, code: &'static str, message: String, span: Span) {
        self.faults.push(Fault {
            code,
            message,
            span,
            path: self.path.join("/"),
        });
    }

    fn find(&self, name: &str) -> Option<(usize, usize)> {
        self.scopes
            .iter()
            .enumerate()
            .rev()
            .find_map(|(s, scope)| scope.iter().rposition(|v| v.name == name).map(|i| (s, i)))
    }

    fn snapshot(&self) -> State {
        self.scopes
            .iter()
            .map(|s| s.iter().map(|v| v.live).collect())
            .collect()
    }

    fn restore(&mut self, state: &State) {
        for (scope, flags) in self.scopes.iter_mut().zip(state) {
            for (v, live) in scope.iter_mut().zip(flags) {
                v.live = *live;
            }
        }
    }

    /// Names of the owners whose state differs between two snapshots.
    fn differing(&self, a: &State, b: &State) -> Vec<String> {
        let mut names = Vec::new();
        for (s, scope) in self.scopes.iter().enumerate() {
            for (i, v) in scope.iter().enumerate() {
                let at = |st: &State| st.get(s).and_then(|x| x.get(i)).copied();
                if v.owner && at(a) != at(b) {
                    names.push(format!("`{}`", v.name));
                }
            }
        }
        names
    }

    /// Owners that hold a vec now, the innermost and latest first.
    fn live_owners(&self) -> Vec<String> {
        self.scopes
            .iter()
            .rev()
            .flat_map(|s| s.iter().rev())
            .filter(|v| v.owner && v.live)
            .map(|v| v.name.clone())
            .collect()
    }

    /// A read of `name`; `consume` makes it a move. Returns whether `name` is an owner.
    fn use_var(&mut self, name: &str, span: Span, consume: bool) -> bool {
        let Some((s, i)) = self.find(name) else {
            return false;
        };
        let v = &mut self.scopes[s][i];
        if !v.owner {
            return false;
        }
        if !v.live {
            let msg = format!("`{name}` was moved and cannot be used here");
            self.fault("E0602", msg, span);
        } else if consume {
            v.live = false;
        }
        true
    }

    /// Walks child `i` of `parent`; returns whether it yields a vec to its taker.
    fn sub(&mut self, parent: &Node, i: usize) -> bool {
        self.path.push(child_label(parent.kind, i));
        let owned = self.expr(&parent.kids[i]);
        self.path.pop();
        owned
    }

    fn expr(&mut self, n: &Node) -> bool {
        match n.kind {
            Kind::Var => self.use_var(&n.val, n.span, true),
            Kind::Ref => {
                self.use_var(&n.kids[0].val, n.span, false);
                false
            }
            Kind::Index => {
                self.sub(n, 0);
                self.use_var(&n.val, n.span, false);
                false
            }
            Kind::Call => self.call(n),
            _ => {
                for i in 0..n.kids.len() {
                    self.sub(n, i);
                }
                false
            }
        }
    }

    fn is_live(&self, name: &str) -> bool {
        self.find(name)
            .is_some_and(|(s, i)| self.scopes[s][i].owner && self.scopes[s][i].live)
    }

    fn call(&mut self, n: &Node) -> bool {
        // What the callee reads in place while it runs: the `&v` arguments, and
        // the variables a builtin only looks at. None of them may be moved by
        // another argument of the same call, or the callee would read memory
        // that was already freed or moved.
        let lent: Vec<(&str, bool)> = n
            .kids
            .iter()
            .enumerate()
            .filter_map(|(i, a)| match a.kind {
                Kind::Ref => Some(a.kids[0].val.as_str()),
                Kind::Var if only_looks(&n.val, i) => Some(a.val.as_str()),
                _ => None,
            })
            .map(|name| (name, self.is_live(name)))
            .collect();
        for (i, arg) in n.kids.iter().enumerate() {
            let looks = only_looks(&n.val, i);
            if looks && arg.kind == Kind::Var {
                self.use_var(&arg.val, arg.span, false);
            } else if self.sub(n, i) && looks {
                let msg = format!(
                    "`{}` only looks at it, so a vec or string made on the spot would be left behind; bind it with `let` first",
                    n.val
                );
                self.fault("E0607", msg, arg.span);
            }
        }
        for (name, was_live) in lent {
            if was_live && !self.is_live(name) {
                let msg = format!(
                    "`{name}` is read in place by `{}` and moved by another argument of the same call",
                    n.val
                );
                self.fault("E0608", msg, n.span);
            }
        }
        self.sigs
            .fn_types(&n.val)
            .is_some_and(|(_, ret)| ret.is_owned())
    }

    /// A block; with `function_body`, the parameters are freed at its end too.
    fn block(&mut self, b: &Node, function_body: bool) -> Node {
        self.scopes.push(Vec::new());
        let mut out = Vec::new();
        let mut leaves = false;
        for (i, s) in b.kids.iter().enumerate() {
            self.path.push(child_label(b.kind, i));
            out.extend(self.stmt(s));
            self.path.pop();
            leaves |= stmt_returns(s);
        }
        let scope = self.scopes.pop().unwrap_or_default();
        if !leaves {
            let owned = scope.iter().rev().filter(|v| v.owner && v.live);
            out.extend(owned.map(|v| free_stmt(&v.name, b.span)));
            if function_body {
                let params = self.scopes[0].iter().rev().filter(|v| v.owner && v.live);
                out.extend(params.map(|v| free_stmt(&v.name, b.span)));
            }
        }
        let mut block = b.clone();
        block.kids = out;
        block
    }

    fn stmt(&mut self, s: &Node) -> Vec<Node> {
        match s.kind {
            Kind::Let | Kind::LetMut => {
                let made = self.sub(s, 1);
                let owner = made || owns(&s.kids[0].val);
                if let Some((si, vi)) = self.find(&s.val) {
                    let old = &self.scopes[si][vi];
                    if old.owner && old.live {
                        let msg = format!("`{}` would hide a vec that is still alive", s.val);
                        self.fault("E0606", msg, s.span);
                    }
                }
                if let Some(scope) = self.scopes.last_mut() {
                    scope.push(Var {
                        name: s.val.clone(),
                        owner,
                        live: owner,
                    });
                }
                vec![s.clone()]
            }
            Kind::Assign => {
                self.sub(s, 0);
                if let Some((si, vi)) = self.find(&s.val) {
                    let v = &mut self.scopes[si][vi];
                    if v.owner {
                        let was_live = v.live;
                        v.live = true;
                        if was_live {
                            let msg = format!(
                                "`{0}` still holds a vec, so assigning to it would leak that vec; hand it over first, as in `{0} = vec_push({0}, ..)`",
                                s.val
                            );
                            self.fault("E0603", msg, s.span);
                        }
                    }
                }
                vec![s.clone()]
            }
            Kind::AssignIndex => {
                self.sub(s, 0);
                self.sub(s, 1);
                self.use_var(&s.val, s.span, false);
                vec![s.clone()]
            }
            Kind::ExprStmt => {
                if self.sub(s, 0) {
                    let msg = "this vec is never bound, so it would leak; bind it with `let` or pass it on"
                        .to_string();
                    self.fault("E0601", msg, s.span);
                }
                vec![s.clone()]
            }
            Kind::Return => self.leave(s),
            Kind::If => vec![self.branch(s)],
            Kind::While => vec![self.repeat(s)],
            _ => vec![s.clone()],
        }
    }

    /// `return`: the value is computed first, then whatever is still owned is
    /// freed, then the function returns.
    fn leave(&mut self, s: &Node) -> Vec<Node> {
        let has_value = !s.kids.is_empty();
        if has_value {
            self.sub(s, 0);
        }
        let owned = self.live_owners();
        if owned.is_empty() {
            return vec![s.clone()];
        }
        let mut out = Vec::new();
        let mut ret = s.clone();
        if has_value {
            let temp = format!("__r{}", self.temps);
            self.temps += 1;
            let kind = Node::new(Kind::Type, "_", vec![]);
            out.push(Node::new(Kind::Let, temp.clone(), vec![kind, s.kids[0].clone()]).at(s.span));
            ret.kids = vec![Node::new(Kind::Var, temp, vec![]).at(s.span)];
        }
        out.extend(owned.iter().map(|name| free_stmt(name, s.span)));
        out.push(ret);
        out
    }

    fn branch(&mut self, s: &Node) -> Node {
        self.sub(s, 0);
        let before = self.snapshot();
        let mut node = s.clone();

        self.path.push(child_label(Kind::If, 1));
        node.kids[1] = self.block(&s.kids[1], false);
        self.path.pop();
        let then_state = self.snapshot();
        let then_leaves = stmt_returns_block(&s.kids[1]);

        self.restore(&before);
        let mut else_leaves = false;
        if let Some(e) = s.kids.get(2) {
            self.path.push(child_label(Kind::If, 2));
            if e.kind == Kind::If {
                node.kids[2] = self.branch(e);
                else_leaves = stmt_returns(e);
            } else {
                node.kids[2] = self.block(e, false);
                else_leaves = stmt_returns_block(e);
            }
            self.path.pop();
        }
        let else_state = self.snapshot();

        let after = match (then_leaves, else_leaves) {
            (false, true) | (true, true) => then_state,
            (true, false) => else_state,
            (false, false) => {
                let names = self.differing(&then_state, &else_state);
                if !names.is_empty() {
                    let msg = format!(
                        "{} is moved on one path but not on the other; move it on both or on neither",
                        names.join(", ")
                    );
                    self.fault("E0604", msg, s.span);
                }
                then_state
            }
        };
        self.restore(&after);
        node
    }

    fn repeat(&mut self, s: &Node) -> Node {
        let entry = self.snapshot();
        self.sub(s, 0);
        let mut node = s.clone();
        self.path.push(child_label(Kind::While, 1));
        node.kids[1] = self.block(&s.kids[1], false);
        self.path.pop();
        let after = self.snapshot();
        if !stmt_returns_block(&s.kids[1]) {
            let names = self.differing(&entry, &after);
            if !names.is_empty() {
                let msg = format!(
                    "{} is moved inside the loop, so the next round would use it again; give it a new vec before the body ends",
                    names.join(", ")
                );
                self.fault("E0605", msg, s.span);
            }
        }
        self.restore(&entry);
        node
    }
}

/// Whether a block ends every path with a `return`.
fn stmt_returns_block(b: &Node) -> bool {
    b.kids.iter().any(stmt_returns)
}
