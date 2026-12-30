//! Chains whose lambdas do something that shows. In Rust `v.iter().map(f)` does nothing until its
//! values are asked for, one after the other. Where such a chain is kept or handed on, it is a list
//! here, so what `f` prints would come at another time.

use crate::ast::{Kind, Node};

use super::{Parser, R};

const CHAINS: [&str; 17] = [
    crate::ast::TAKE_SOME,
    ".map",
    ".filter",
    ".filter_map",
    ".flat_map",
    ".inspect",
    ".take",
    ".take_while",
    ".skip",
    ".skip_while",
    ".map_while",
    ".enumerate",
    ".zip",
    ".chain",
    ".rev",
    ".step_by",
    ".scan",
];

/// Whether a lambda in the chain `n` prints, or changes a variable from around it.
pub(super) fn shows(n: &Node) -> bool {
    fn acts<'n>(n: &'n Node, own: &mut Vec<&'n str>) -> bool {
        let is_own = |own: &[&str], name: &str| {
            let root = name.split('.').next().unwrap_or(name);
            own.contains(&root)
        };
        match n.kind {
            Kind::Let | Kind::LetMut | Kind::LetTuple | Kind::Bind | Kind::ForEach => {
                own.extend(crate::names::all(&n.val));
            }
            Kind::Call if n.val.starts_with("print") || n.val.starts_with("eprint") => return true,
            Kind::Assign if !is_own(own, &n.val) => return true,
            // What is in a `RefCell`, behind a lock or in a `Cell`.
            Kind::Call if matches!(&*n.val, ".borrow_mut" | ".lock") => return true,
            Kind::Call if n.val == ".set" && n.kids.len() == 2 => return true,
            _ => {}
        }
        n.kids.iter().any(|k| acts(k, own))
    }
    let is_chain = n.kind == Kind::Call && CHAINS.contains(&n.val.as_str());
    let Some((from, given)) = n.kids.split_first().filter(|_| is_chain) else {
        return false;
    };
    let is_acting = |k: &Node| k.kind == Kind::Lambda && acts(k, &mut Vec::new());
    given.iter().any(is_acting) || shows(from)
}

/// Whether a chain begins with a range: `(0..n).map(..)`
pub(super) fn is_of_range(n: &Node) -> bool {
    match (n.kind, n.kids.first()) {
        (Kind::Call, Some(first)) => is_of_range(first),
        _ => n.kind == Kind::Range,
    }
}

impl Parser {
    /// Notes that `.iter()` or the like was called on what begins at `start`, or `.collect()`.
    pub(super) fn note_chain(&mut self, name: &str, start: u32) {
        match name {
            "iter" | "into_iter" | "iter_mut" => self.chains.push((start, true)),
            "collect" => self.chains.push((start, false)),
            _ => {}
        }
    }

    /// Whether `n` goes through something by an iterator that nobody collects.
    fn is_uncollected(&self, n: &Node) -> bool {
        let of_this = |(start, _): &&(u32, bool)| *start == n.span.start;
        if let Some((_, is_open)) = self.chains.iter().rev().find(of_this) {
            return *is_open;
        }
        is_of_range(n)
    }

    /// Refuses a chain that would do now what it does later in Rust.
    pub(super) fn not_too_early(&self, n: &Node) -> R<()> {
        if !shows(n) || !self.is_uncollected(n) {
            return Ok(());
        }
        let msg = "this chain prints or changes something, value by value when it is gone through, and here it would do all of that at once; put it into the `for` loop that goes through it, or end it with `.collect::<Vec<_>>()` to have it done here";
        Err(crate::lexer::SyntaxError {
            code: "E0408",
            msg: msg.to_string(),
            start: n.span.start,
            end: n.span.end,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::parser::parse_all;

    fn code_of(body: &str) -> Option<&'static str> {
        let text = format!("fn show(v: impl Iterator<Item = i32>) {{}}\n{body}\n");
        parse_all(&text, 0, "").err().map(|e| e[0].code)
    }

    #[test]
    fn a_chain_that_prints_is_not_kept_or_handed_on() {
        let late = [
            "fn main() { show([1, 2].iter().map(|x| { println!(\"{x}\"); x * 2 })); }",
            "fn main() { let it = v.iter().map(|x| { println!(\"{x}\"); x }); }",
            "fn main() { let mut n = 0; show((0..9).inspect(|_| n += 1)); }",
            "fn f() -> impl Iterator<Item = i32> { (0..9).map(|x| { println!(\"{x}\"); x }) }",
        ];
        for body in late {
            assert_eq!(code_of(body), Some("E0408"), "{body}");
        }
        let fine = [
            "fn main() { let o = Some(3).map(|x| { println!(\"{x}\"); x }); }",
            "fn main() { let v: Vec<i32> = v.iter().map(|x| { println!(\"{x}\"); x }).collect(); }",
            "fn main() { for x in v.iter().map(|x| { println!(\"{x}\"); x }) { println!(\"{x}\"); } }",
            "fn main() { show([1, 2].iter().map(|x| { let mut a = x; a += 1; a })); }",
        ];
        for body in fine {
            assert_eq!(code_of(body), None, "{body}");
        }
    }
}
