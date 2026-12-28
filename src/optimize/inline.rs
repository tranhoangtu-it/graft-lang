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
//!   the call still happens once and in order.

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
}

pub(super) struct Candidate {
    params: Vec<String>,
    body: Node,
    reads: Vec<Reads>,
    /// The body can divide by something that is not a non-zero constant.
    traps: bool,
}

fn scalar(ty: &str) -> bool {
    matches!(ty, "i64" | "bool" | "f64")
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
    let mut reads = vec![Reads::default(); names.len()];
    let mut size = 0;
    if !scan(body, &names, false, &mut reads, &mut size) || size > MAX_BODY_NODES {
        return None;
    }
    Some(Candidate {
        traps: !is_trap_free(body),
        params: names,
        body: body.clone(),
        reads,
    })
}

/// Whether the expression is made of literals, parameters and operators only;
/// counts the reads of each parameter and the nodes.
fn scan(
    n: &Node,
    names: &[String],
    skippable: bool,
    reads: &mut [Reads],
    size: &mut usize,
) -> bool {
    *size += 1;
    if *size > MAX_BODY_NODES {
        return false;
    }
    match n.kind {
        Kind::Int | Kind::Bool | Kind::Char | Kind::Float => true,
        Kind::Var => match names.iter().position(|p| *p == n.val) {
            Some(i) => {
                reads[i].count += 1;
                reads[i].conditional |= skippable;
                true
            }
            None => false,
        },
        Kind::Unary => scan(&n.kids[0], names, skippable, reads, size),
        Kind::Binary => {
            let short = matches!(n.val.as_str(), "&&" | "||");
            scan(&n.kids[0], names, skippable, reads, size)
                && scan(&n.kids[1], names, skippable || short, reads, size)
        }
        _ => false,
    }
}

/// No division by anything but a non-zero constant.
fn is_trap_free(n: &Node) -> bool {
    let divides = matches!(n.val.as_str(), "/" | "%")
        && n.kind == Kind::Binary
        && n.ty.get() != Some(Ty::F64);
    let safe = !divides || matches!(lit(&n.kids[1]), Some(Lit::Int(d)) if d != 0);
    safe && n.kids.iter().all(is_trap_free)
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
        if let Some(body) = callee.and_then(|c| c.instantiate(&n.kids)) {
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
    /// what the program can observe.
    fn instantiate(&self, args: &[Node]) -> Option<Node> {
        if args.len() != self.params.len() || !args.iter().all(is_plain) {
            return None;
        }
        let calling: Vec<usize> = (0..args.len()).filter(|&i| has_call(&args[i])).collect();
        match calling[..] {
            [] => {}
            [i] => {
                // Read once and unconditionally is what the loop below demands of an
                // argument that calls: it is neither simple nor cheap.
                let others_quiet = args
                    .iter()
                    .enumerate()
                    .all(|(j, a)| j == i || is_simple(a) && !share_a_name(a, &args[i]));
                if self.traps || !others_quiet {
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
        Some(self.substitute(&self.body, args))
    }

    fn substitute(&self, n: &Node, args: &[Node]) -> Node {
        if n.kind == Kind::Var {
            if let Some(i) = self.params.iter().position(|p| *p == n.val) {
                return args[i].clone();
            }
        }
        n.with_kids(n.kids.iter().map(|k| self.substitute(k, args)).collect())
    }
}
