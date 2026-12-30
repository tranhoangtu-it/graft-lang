// Compare with rustc: alternatives that give names.
#![allow(unused)]
#[derive(Debug, Clone)]
enum Expr { Num(i64), Add(Box<Expr>, Box<Expr>), Sub(Box<Expr>, Box<Expr>), Neg(Box<Expr>), Var(String), Str { s: String } }
impl Expr {
    fn size(&self) -> usize { match self { Expr::Add(a, b) | Expr::Sub(a, b) => 1 + a.size() + b.size(), Expr::Neg(e) => 1 + e.size(), Expr::Num(_) | Expr::Var(_) | Expr::Str { .. } => 1 } }
    fn into_text(self) -> String { match self { Expr::Var(s) | Expr::Str { s } => s, Expr::Num(n) => n.to_string(), Expr::Add(a, _) | Expr::Sub(_, a) | Expr::Neg(a) => a.into_text() } }
}
enum Ev { A { n: i32 }, B { n: i32, m: i32 }, C(i32), D }
fn ev(e: &Ev) -> i32 { match e { Ev::A { n } | Ev::B { n, .. } | Ev::C(n) if *n > 0 => *n, Ev::B { m: n, .. } => -n, Ev::A { .. } | Ev::C(..) | Ev::D => 0 } }
fn one(a: Option<i32>, b: Option<i32>) -> String { match (a, b) { (Some(x), None) | (None, Some(x)) => format!("one {x}"), (Some(x), Some(y)) => format!("two {x} {y}"), (None, None) => "none".into() } }
fn deep(v: Option<Result<i32, i32>>) -> i32 { match v { Some(Ok(n) | Err(n)) => n, None => -1 } }
fn two(v: (Result<i32, i32>, Result<i32, i32>)) -> i32 { match v { (Ok(a) | Err(a), Ok(b) | Err(b)) => a * 10 + b } }
fn main() {
    let e = Expr::Add(Box::new(Expr::Neg(Box::new(Expr::Num(3)))), Box::new(Expr::Sub(Box::new(Expr::Var("x".into())), Box::new(Expr::Str { s: "y".into() }))));
    println!("{} {}", e.size(), e.clone().into_text());
    if let Expr::Add(a, b) | Expr::Sub(a, b) = &e { println!("{} {}", a.size(), b.size()); } else { println!("no"); }
    if let Expr::Var(s) | Expr::Str { s } = (Expr::Str { s: "k".into() }) { println!("{s}"); }
    for v in [Ev::A { n: 1 }, Ev::A { n: 0 }, Ev::B { n: 0, m: 5 }, Ev::B { n: 2, m: 5 }, Ev::C(4), Ev::D] { println!("{}", ev(&v)); }
    println!("{} {} {} {}", one(Some(1), None), one(None, Some(2)), one(Some(1), Some(2)), one(None, None));
    println!("{} {} {}", deep(Some(Ok(1))), deep(Some(Err(2))), deep(None));
    println!("{}", two((Ok(1), Err(2))));
    let (Ok(n) | Err(n)): Result<i32, i32> = Err(5);
    println!("{n}");
    let mut q = vec![Ev::D, Ev::C(3), Ev::A { n: 9 }];
    while let Some(Ev::A { n } | Ev::C(n)) = q.pop() { println!("{n}"); }
    let v: Result<i32, i32> = Ok(3);
    println!("{}", matches!(v, Ok(n) | Err(n) if n > 2));
    let (Ev::A { n: k } | Ev::C(k)) = Ev::C(8) else { return };
    println!("{k}");
}
