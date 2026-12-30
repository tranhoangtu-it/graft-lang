use std::fmt;
enum Expr { Num(f64), Var(String), Bin(Box<Expr>, char, Box<Expr>), Call { name: String, args: Vec<Expr> }, Nil }
impl fmt::Debug for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Num(n) => write!(f, "{}", n),
            Expr::Var(v) => f.write_str(v),
            Expr::Bin(a, op, b) => write!(f, "({:?} {} {:?})", a, op, b),
            Expr::Call { name, args } => f.debug_struct("Call").field("name", name).field("args", args).finish(),
            Expr::Nil => Ok(()),
        }
    }
}
fn main() {
    let e = Expr::Bin(Box::new(Expr::Num(1.5)), '+', Box::new(Expr::Call { name: "f".into(), args: vec![Expr::Var("x".into()), Expr::Nil, Expr::Num(2.0)] }));
    println!("{:?}", e); println!("{:#?}", e); println!("{:?}", vec![Expr::Num(1.0), e]);
}
