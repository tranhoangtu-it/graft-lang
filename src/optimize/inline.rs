//! Inlining of small functions made of one `return` of an expression.
//!
//! A call is replaced by the callee's expression with the arguments put in for
//! the parameters. What the program can observe must not change: the output of
//! its calls and whether it traps. So the arguments are only moved when
//! - a parameter read more than once, or never, gets an argument with no effect
//!   to repeat or lose,
//! - a parameter read only when `&&`/`||` lets it be gets an argument that
//!   cannot call or trap, since the call used to evaluate it in every case, and
//! - an argument that calls is the only effect left: the others cannot call or
//!   trap, the call cannot change what they read, and the callee cannot trap, so
//!   the call still happens once and in order, and
//! - of several arguments that can trap, the callee reads them in order and before it
//!   can trap itself, so the program still stops at the same one.
//!
//! What traps in the place of a call is reported with the line of the call.

use std::collections::HashMap;

use super::fold::{has_call, is_simple, lit, Lit};
use crate::ast::{type_params, Kind, Node};
use crate::types::Ty;

/// Most nodes in an expression worth copying into every caller.
const MAX_BODY_NODES: usize = 24;

#[derive(Clone, Copy, Default)]
struct Reads {
    count: usize,
    /// One of the reads sits where `&&` or `||` may skip it.
    conditional: bool,
    /// How much of the body is evaluated before the last read.
    at: usize,
}

pub(super) struct Candidate {
    params: Vec<String>,
    body: Node,
    reads: Vec<Reads>,
    /// How much of the body is evaluated before it can trap, when it divides by
    /// something that is not a non-zero constant.
    traps_at: Option<usize>,
}

/// What `scan` finds out about a body.
struct Scan<'a> {
    names: &'a [String],
    reads: Vec<Reads>,
    /// Nodes evaluated so far.
    size: usize,
    traps_at: Option<usize>,
}

fn scalar(ty: &str) -> bool {
    matches!(ty, "i64" | "bool" | "f64" | "f32")
}

/// The functions that can be inlined, by name.
pub(super) fn candidates(items: &[Node]) -> HashMap<String, Candidate> {
    items
        .iter()
        .filter_map(|f| candidate(f).map(|c| (f.val.clone(), c)))
        .collect()
}

fn candidate(f: &Node) -> Option<Candidate> {
    if f.kind != Kind::Fn
        || f.val == "main"
        || !f.kids[2].kids.is_empty()
        || !type_params(f).is_empty()
    {
        return None;
    }
    let params = &f.kids[0].kids;
    if !params.iter().all(|p| scalar(&p.kids[0].val)) || !scalar(&f.kids[1].val) {
        return None;
    }
    let [ret] = f.kids[3].kids.as_slice() else {
        return None;
    };
    if ret.kind != Kind::Return || ret.kids.len() != 1 {
        return None;
    }
    let body = &ret.kids[0];
    let names: Vec<String> = params.iter().map(|p| p.val.clone()).collect();
    let mut scan = Scan {
        reads: vec![Reads::default(); names.len()],
        names: &names,
        size: 0,
        traps_at: None,
    };
    if !scan.expression(body, false) {
        return None;
    }
    let Scan {
        reads, traps_at, ..
    } = scan;
    Some(Candidate {
        traps_at,
        params: names,
        body: body.clone(),
        reads,
    })
}

impl Scan<'_> {
    /// Whether the expression is made of literals, parameters and operators only, and
    /// not too many. Looks at everything in the order of evaluation.
    fn expression(&mut self, n: &Node, skippable: bool) -> bool {
        let fine = match n.kind {
            Kind::Int | Kind::Bool | Kind::Char | Kind::Float => true,
            Kind::Var => match self.names.iter().position(|p| *p == n.val) {
                Some(i) => {
                    let read = &mut self.reads[i];
                    read.count += 1;
                    read.conditional |= skippable;
                    read.at = self.size;
                    true
                }
                None => false,
            },
            Kind::Unary => self.expression(&n.kids[0], skippable),
            Kind::Binary => {
                let short = matches!(n.val.as_str(), "&&" | "||");
                self.expression(&n.kids[0], skippable)
                    && self.expression(&n.kids[1], skippable || short)
            }
            _ => false,
        };
        if can_trap(n) {
            self.traps_at.get_or_insert(self.size);
        }
        self.size += 1;
        fine && self.size <= MAX_BODY_NODES
    }
}

/// Division by anything but a non-zero constant.
fn can_trap(n: &Node) -> bool {
    let divides = matches!(n.val.as_str(), "/" | "%")
        && n.kind == Kind::Binary
        && !n.ty.get().is_some_and(Ty::has_point);
    divides && !matches!(lit(&n.kids[1]), Some(Lit::Int(d)) if d != 0)
}

/// Whether reading the expression again costs about nothing.
fn is_cheap(n: &Node) -> bool {
    match n.kind {
        Kind::Int | Kind::Bool | Kind::Char | Kind::Float | Kind::Var => true,
        Kind::Unary => is_cheap(&n.kids[0]),
        _ => false,
    }
}

/// Inlines every call of a candidate in the function; true when one was.
pub(super) fn function(f: &mut Node, candidates: &HashMap<String, Candidate>) -> bool {
    expand(&mut f.kids[3], candidates)
}

fn expand(n: &mut Node, candidates: &HashMap<String, Candidate>) -> bool {
    let mut changed = false;
    for k in &mut n.kids {
        changed |= expand(k, candidates);
    }
    if n.kind == Kind::Call {
        let callee = match n.target.get() {
            Some(Ty::Named(name, [])) => candidates.get(name),
            _ => None,
        };
        if let Some(body) = callee.and_then(|c| c.instantiate(&n.kids, n.line.get())) {
            *n = body;
            changed = true;
        }
    }
    changed
}

/// Whether the expression is made of operators, places and calls only, so that it
/// changes nothing but through its calls.
fn is_plain(n: &Node) -> bool {
    let plain = matches!(
        n.kind,
        Kind::Int
            | Kind::Bool
            | Kind::Char
            | Kind::Float
            | Kind::Str
            | Kind::Var
            | Kind::Unary
            | Kind::Binary
            | Kind::Call
            | Kind::Index
            | Kind::Field
            | Kind::Ref
    );
    plain && n.kids.iter().all(is_plain)
}

/// The variables an expression names.
fn names<'n>(n: &'n Node, out: &mut Vec<&'n str>) {
    if n.kind == Kind::Var {
        out.push(n.val.split('.').next().unwrap_or(&n.val));
    }
    for k in &n.kids {
        names(k, out);
    }
}

fn share_a_name(a: &Node, b: &Node) -> bool {
    let (mut left, mut right) = (Vec::new(), Vec::new());
    names(a, &mut left);
    names(b, &mut right);
    left.iter().any(|x| right.contains(x))
}

impl Candidate {
    /// The body with `args` for the parameters, or `None` when that would change
    /// what the program can observe. `line` is that of the call.
    fn instantiate(&self, args: &[Node], line: u32) -> Option<Node> {
        if args.len() != self.params.len() || !args.iter().all(is_plain) {
            return None;
        }
        let calling: Vec<usize> = (0..args.len()).filter(|&i| has_call(&args[i])).collect();
        match calling[..] {
            [] => {}
            [i] => {
                // Read once, unconditionally and before anything can trap is what the loops
                // below demand of an argument that calls: it is neither simple nor cheap.
                let others_quiet = args
                    .iter()
                    .enumerate()
                    .all(|(j, a)| j == i || is_simple(a) && !share_a_name(a, &args[i]));
                if !others_quiet {
                    return None;
                }
            }
            _ => return None,
        }
        for (arg, r) in args.iter().zip(&self.reads) {
            let allowed = match (r.count, r.conditional) {
                (0, _) | (_, true) => is_simple(arg),
                (1, false) => true,
                _ => is_cheap(arg),
            };
            if !allowed {
                return None;
            }
        }
        // Read once and unconditionally, those that can trap have one place in the order.
        let mut before = None;
        for (_, r) in args.iter().zip(&self.reads).filter(|(a, _)| !is_simple(a)) {
            let in_order = before.is_none_or(|b| b < r.at);
            if !in_order || self.traps_at.is_some_and(|t| t < r.at) {
                return None;
            }
            before = Some(r.at);
        }
        Some(self.substitute(&self.body, args, line))
    }

    fn substitute(&self, n: &Node, args: &[Node], line: u32) -> Node {
        if n.kind == Kind::Var {
            if let Some(i) = self.params.iter().position(|p| *p == n.val) {
                return args[i].clone();
            }
        }
        let kids = n.kids.iter().map(|k| self.substitute(k, args, line));
        let made = n.with_kids(kids.collect());
        made.line.set(line);
        made
    }
}
