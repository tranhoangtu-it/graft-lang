// Compare with rustc: expressions made simpler.
#![allow(unused)]
use std::fmt;
use std::rc::Rc;
#[derive(Debug, Clone, PartialEq)]
enum Expr { Num(i64), Var(&'static str), Bin(Op, Rc<Expr>, Rc<Expr>), Neg(Rc<Expr>), Call { name: String, args: Vec<Expr> } }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op { Add, Sub, Mul, Div }
use Expr::*;
impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Num(n @ i64::MIN..=-1) => write!(f, "({n})"),
            Num(n) => write!(f, "{n}"),
            Var(v) => write!(f, "{v}"),
            Bin(op @ (Op::Add | Op::Sub), a, b) => write!(f, "({a} {} {b})", if *op == Op::Add { '+' } else { '-' }),
            Bin(op, a, b) => write!(f, "{a}{}{b}", if let Op::Mul = op { "*" } else { "/" }),
            Neg(e) => write!(f, "-{e}"),
            Call { name, args } => { write!(f, "{name}(")?; for (i, a) in args.iter().enumerate() { if i > 0 { write!(f, ", ")?; } write!(f, "{a}")?; } write!(f, ")") }
        }
    }
}
fn bin(op: Op, a: Expr, b: Expr) -> Expr { Bin(op, Rc::new(a), Rc::new(b)) }
fn simp(e: &Expr) -> Expr {
    match e {
        Bin(op, a, b) => match (op, simp(a), simp(b)) {
            (Op::Add, Num(0), x) | (Op::Add | Op::Sub, x, Num(0)) | (Op::Mul, Num(1), x) | (Op::Mul | Op::Div, x, Num(1)) => x,
            (Op::Mul, Num(0), _) | (Op::Mul, _, Num(0)) => Num(0),
            (Op::Add, Num(a), Num(b)) => Num(a + b),
            (Op::Mul, Num(a), Num(b)) => Num(a * b),
            (Op::Div, _, Num(0)) => Call { name: "nan".into(), args: vec![] },
            (&op, a, b) => bin(op, a, b),
        },
        Neg(inner) => match &**inner { Neg(x) => simp(x), Num(n) => Num(-n), other => Neg(Rc::new(simp(other))) },
        Call { name, args } if args.is_empty() && name == "zero" => Num(0),
        Call { name, args } => Call { name: name.clone(), args: args.iter().map(simp).collect() },
        other @ (Num(_) | Var(_)) => other.clone(),
    }
}
fn main() {
    let x = Var("x");
    let all = vec![
        bin(Op::Add, Num(0), x.clone()), bin(Op::Sub, x.clone(), Num(0)), bin(Op::Mul, bin(Op::Add, Num(1), Num(2)), bin(Op::Div, x.clone(), Num(1))),
        bin(Op::Mul, x.clone(), Num(0)), bin(Op::Div, Num(4), Num(0)), Neg(Rc::new(Neg(Rc::new(x.clone())))), Neg(Rc::new(Num(5))),
        Call { name: "f".into(), args: vec![bin(Op::Add, Num(2), Num(3)), Call { name: "zero".into(), args: vec![] }] }, bin(Op::Sub, x.clone(), Num(-3)),
    ];
    for e in &all { println!("{e} => {}", simp(e)); }
}
