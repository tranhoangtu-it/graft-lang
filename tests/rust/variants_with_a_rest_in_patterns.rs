// Compare with rustc: variants with a rest in patterns.
#![allow(unused)]
#[derive(Debug, Clone)]
struct P(i32, String, bool, f64);
#[derive(Debug, Clone)]
enum Op { Bin(char, Box<Op>, Box<Op>), Num(i64), Call(String, Vec<Op>, usize), Unit }
impl Op {
    fn precedence(&self) -> u8 {
        match self { Op::Bin('*', ..) | Op::Bin('/', ..) => 2, Op::Bin(..) => 1, Op::Num(_) => 9, Op::Call(.., n) => *n as u8, Op::Unit => 0 }
    }
    fn name(&self) -> String {
        match self { Op::Bin(op, ..) => op.to_string(), Op::Call(name, ..) => name.clone(), Op::Num(n) => n.to_string(), Op::Unit => String::new() }
    }
}
fn main() {
    let p = P(1, "a".into(), true, 2.5);
    let P(x, ..) = p;
    println!("{x}");
    let P(.., f) = &p;
    println!("{f}");
    let P(n, s, ..) = &p;
    println!("{n}{s}");
    let P(n, .., f) = p.clone();
    println!("{n}{f}");
    match p { P(1, ref s, ..) => println!("one {s}"), P(..) => println!("other") }
    let e = Op::Bin('+', Box::new(Op::Num(1)), Box::new(Op::Bin('*', Box::new(Op::Num(2)), Box::new(Op::Call("f".into(), vec![Op::Unit], 7)))));
    fn walk(e: &Op, d: usize) {
        println!("{:w$}{} {}", "", e.name(), e.precedence(), w = d);
        if let Op::Bin(_, l, r) = e { walk(l, d + 2); walk(r, d + 2); }
        if let Op::Call(_, args, ..) = e { for a in args { walk(a, d + 2); } }
    }
    walk(&e, 0);
    if let Op::Bin(.., r) = &e { println!("{}", r.name()); }
    if let Op::Bin(_, .., r) = &e { println!("{:?}", r); }
}
