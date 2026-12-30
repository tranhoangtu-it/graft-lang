//! Chains whose lambdas do something that shows. In Rust `v.iter().map(f)` does nothing until its
//! values are asked for, one after the other. Where such a chain is kept or handed on, it is a list
//! here, so what `f` prints would come at another time.

use std::collections::{HashMap, HashSet};

use crate::ast::{Kind, Node};
use crate::defs::last_part;
use crate::lexer::{Token, T};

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

/// The own name of the function in `list.push` or `Stack::push`.
fn own_name(name: &str) -> &str {
    let name = last_part(name);
    name.rsplit('.').next().unwrap_or(name)
}

/// The functions of a file that print or change something in a `Cell` or the like, themselves
/// or by what they call. A call means any function of its name here.
pub(super) fn acting(toks: &[Token]) -> HashSet<String> {
    let mut callers = HashMap::new();
    let found = acting_themselves(toks, None);
    // Most programs have none, and nobody has to look at the calls then.
    if found.iter().all(|name| *name == "main") {
        return HashSet::new();
    }
    let mut acting = acting_themselves(toks, Some(&mut callers));
    let mut pending: Vec<&str> = acting.iter().copied().collect();
    while let Some(name) = pending.pop() {
        for caller in callers.remove(name).unwrap_or_default() {
            if acting.insert(caller) {
                pending.push(caller);
            }
        }
    }
    acting.into_iter().map(str::to_string).collect()
}

/// The functions that do so themselves. `callers` gets who calls what.
fn acting_themselves<'t>(
    toks: &'t [Token],
    mut callers: Option<&mut HashMap<&'t str, Vec<&'t str>>>,
) -> HashSet<&'t str> {
    let mut acting: HashSet<&str> = HashSet::new();
    // The functions around a token, each with the number of open braces around its body.
    let mut around: Vec<(&str, usize)> = Vec::new();
    let mut named: Option<&str> = None;
    // The parameters of a function can have braces of their own.
    let mut in_params = 0;
    let mut open = 0;
    for w in toks.windows(3) {
        let depth = match &w[0].t {
            T::LParen | T::LBracket => 1,
            T::RParen | T::RBracket => -1,
            _ => 0,
        };
        in_params = if named.is_some() {
            in_params + depth
        } else {
            0
        };
        if in_params > 0 {
            continue;
        }
        match (&w[0].t, &w[1].t) {
            (T::Fn, T::Ident(name)) => named = Some(own_name(name)),
            (T::Semi, _) if around.last().is_none_or(|(_, at)| *at != open) => named = None,
            (T::LBrace, _) => {
                around.extend(named.take().map(|name| (name, open)));
                open += 1;
            }
            (T::RBrace, _) => {
                open = open.saturating_sub(1);
                around.pop_if(|(_, at)| *at == open);
            }
            (T::Ident(name), next) => {
                let Some((function, _)) = around.last() else {
                    continue;
                };
                let name = own_name(name);
                let is_alone = w[2].t == T::RParen;
                let acts = match next {
                    T::Bang => matches!(name, "println" | "print" | "eprintln" | "eprint"),
                    T::LParen if is_alone => matches!(name, "borrow_mut" | "lock"),
                    T::LParen => {
                        matches!(name, "set" | "print" | "eprint")
                    }
                    _ => false,
                };
                if acts {
                    acting.insert(function);
                } else if let (T::LParen, Some(callers)) = (next, &mut callers) {
                    callers.entry(name).or_default().push(function);
                }
            }
            _ => {}
        }
    }
    acting
}

/// Whether a lambda in the chain `n` prints, or changes something from around it. `asked` says
/// whether a function of the program with this name does.
fn shows(n: &Node, asked: &dyn Fn(&str) -> bool) -> bool {
    fn acts<'n>(n: &'n Node, own: &mut Vec<&'n str>, asked: &dyn Fn(&str) -> bool) -> bool {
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
            Kind::Call if asked(own_name(&n.val)) => return true,
            _ => {}
        }
        n.kids.iter().any(|k| acts(k, own, asked))
    }
    let is_chain = n.kind == Kind::Call && CHAINS.contains(&n.val.as_str());
    let Some((from, given)) = n.kids.split_first().filter(|_| is_chain) else {
        return false;
    };
    // What one of these gives is there already: `v.iter().max().map(show)`.
    const GIVES_ONE: [&str; 20] = [
        "find",
        "find_map",
        "first",
        "last",
        "get",
        "nth",
        "next",
        "next_back",
        "max",
        "min",
        "max_by_key",
        "min_by_key",
        "max_by",
        "min_by",
        "greatest",
        "least",
        "greatest_by_key",
        "least_by_key",
        "greatest_by",
        "least_by",
    ];
    if from.kind == Kind::Call && GIVES_ONE.contains(&own_name(&from.val)) {
        return false;
    }
    let is_acting = |k: &Node| match k.kind {
        Kind::Lambda => acts(k, &mut Vec::new(), asked),
        // `.map(show)`
        Kind::Var => !k.val.contains('.') && asked(own_name(&k.val)),
        _ => false,
    };
    given.iter().any(is_acting) || shows(from, asked)
}

/// The same where it is not known which functions of the program do.
pub(super) fn shows_itself(n: &Node) -> bool {
    shows(n, &|_| false)
}

/// Whether a chain begins with a range: `(0..n).map(..)`
pub(super) fn is_of_range(n: &Node) -> bool {
    match (n.kind, n.kids.first()) {
        (Kind::Call, Some(first)) => is_of_range(first),
        _ => n.kind == Kind::Range,
    }
}

impl Parser {
    /// Whether a function in the chain `n` does something that shows.
    pub(super) fn shows(&self, n: &Node) -> bool {
        shows(n, &|name| self.acting.contains(name))
    }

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
        if !self.is_uncollected(n) || !self.shows(n) {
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
            "fn say(x: i32) -> i32 { println!(\"{x}\"); x }\nfn main() { let it = v.iter().map(|x| say(*x)); }",
            "fn say(x: i32) -> i32 { println!(\"{x}\"); x }\nfn main() { let it = v.into_iter().map(say); }",
            "fn main() { let it = v.iter().map(|_| ids.fresh()); }\nimpl Ids { fn fresh(&self) -> u32 { self.next() } fn next(&self) -> u32 { self.n.set(self.n.get() + 1); 0 } }",
        ];
        for body in late {
            assert_eq!(code_of(body), Some("E0408"), "{body}");
        }
        let fine = [
            "fn main() { let o = Some(3).map(|x| { println!(\"{x}\"); x }); }",
            "fn main() { let v: Vec<i32> = v.iter().map(|x| { println!(\"{x}\"); x }).collect(); }",
            "fn main() { for x in v.iter().map(|x| { println!(\"{x}\"); x }) { println!(\"{x}\"); } }",
            "fn main() { show([1, 2].iter().map(|x| { let mut a = x; a += 1; a })); }",
            "fn twice(x: i32) -> i32 { x * 2 }\nfn main() { let it = v.iter().map(|x| twice(*x)); println!(\"{}\", twice(1)); }",
            "fn say(x: i32) -> i32 { println!(\"{x}\"); x }\nfn main() { let all: Vec<i32> = v.iter().map(|x| say(*x)).collect(); }",
        ];
        for body in fine {
            assert_eq!(code_of(body), None, "{body}");
        }
    }
}
