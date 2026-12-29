use std::collections::HashMap;
use std::rc::Rc;
#[derive(Debug, Clone, PartialEq)]
enum Expr { Num(i64), Var(&'static str), Add(Rc<Expr>, Rc<Expr>), Mul(Rc<Expr>, Rc<Expr>), Neg(Rc<Expr>) }
use Expr::*;
fn add(a: Expr, b: Expr) -> Expr { Add(Rc::new(a), Rc::new(b)) }
fn mul(a: Expr, b: Expr) -> Expr { Mul(Rc::new(a), Rc::new(b)) }
fn simplify(e: &Expr) -> Expr {
    match e {
        Add(a, b) => match (simplify(a), simplify(b)) {
            (Num(x), Num(y)) => Num(x + y),
            (Num(0), x) | (x, Num(0)) => x,
            (x, y) if x == y => mul(Num(2), x),
            (x, y) => add(x, y),
        },
        Mul(a, b) => match (simplify(a), simplify(b)) {
            (Num(0), _) | (_, Num(0)) => Num(0),
            (Num(1), x) | (x, Num(1)) => x,
            (Num(x), Num(y)) => Num(x * y),
            (x, y) => mul(x, y),
        },
        Neg(a) => match simplify(a) { Num(n) => Num(-n), Neg(x) => (*x).clone(), x => Neg(Rc::new(x)) },
        other => other.clone(),
    }
}
fn derive(e: &Expr, v: &str) -> Expr {
    match e {
        Num(_) => Num(0),
        Var(x) => Num(if *x == v { 1 } else { 0 }),
        Add(a, b) => add(derive(a, v), derive(b, v)),
        Mul(a, b) => add(mul(derive(a, v), (**b).clone()), mul(a.as_ref().clone(), derive(b, v))),
        Neg(a) => Neg(Rc::new(derive(a, v))),
    }
}
fn eval(e: &Expr, env: &HashMap<&str, i64>) -> Option<i64> {
    Some(match e { Num(n) => *n, Var(v) => *env.get(v)?, Add(a, b) => eval(a, env)? + eval(b, env)?, Mul(a, b) => eval(a, env)?.checked_mul(eval(b, env)?)?, Neg(a) => -eval(a, env)? })
}
fn show(e: &Expr) -> String {
    match e { Num(n) if *n < 0 => format!("({n})"), Num(n) => n.to_string(), Var(v) => v.to_string(), Add(a, b) => format!("({} + {})", show(a), show(b)), Mul(a, b) => format!("{}*{}", show(a), show(b)), Neg(a) => format!("-{}", show(a)) }
}
fn main() {
    let e = add(mul(Var("x"), Var("x")), add(mul(Num(3), Var("x")), add(Num(4), Num(-4))));
    println!("{}", show(&e));
    println!("{}", show(&simplify(&e)));
    let d = simplify(&derive(&e, "x"));
    println!("{} {:?}", show(&d), d);
    let env = HashMap::from([("x", 5)]);
    println!("{:?} {:?} {:?}", eval(&e, &env), eval(&d, &env), eval(&Var("q"), &env));
    println!("{}", show(&simplify(&Neg(Rc::new(Neg(Rc::new(Var("y"))))))));
}
