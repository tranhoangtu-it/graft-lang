// Visitor over an expression tree of boxed traits
trait Expr {
    fn eval(&self) -> f64;
    fn accept(&self, v: &mut dyn Visitor);
    fn show(&self) -> String;
}

trait Visitor {
    fn visit_num(&mut self, n: f64);
    fn visit_bin(&mut self, op: char, left: &dyn Expr, right: &dyn Expr);
    fn visit_neg(&mut self, inner: &dyn Expr);
}

struct Num(f64);
struct Bin { op: char, left: Box<dyn Expr>, right: Box<dyn Expr> }
struct Neg { inner: Box<dyn Expr> }

impl Expr for Num {
    fn eval(&self) -> f64 { self.0 }
    fn accept(&self, v: &mut dyn Visitor) { v.visit_num(self.0); }
    fn show(&self) -> String { format!("{}", self.0) }
}
impl Expr for Bin {
    fn eval(&self) -> f64 {
        let (l, r) = (self.left.eval(), self.right.eval());
        match self.op {
            '+' => l + r,
            '-' => l - r,
            '*' => l * r,
            '/' => l / r,
            _ => panic!("unknown operator {}", self.op),
        }
    }
    fn accept(&self, v: &mut dyn Visitor) { v.visit_bin(self.op, self.left.as_ref(), self.right.as_ref()); }
    fn show(&self) -> String { format!("({} {} {})", self.left.show(), self.op, self.right.show()) }
}
impl Expr for Neg {
    fn eval(&self) -> f64 { -self.inner.eval() }
    fn accept(&self, v: &mut dyn Visitor) { v.visit_neg(&*self.inner); }
    fn show(&self) -> String { format!("-{}", self.inner.show()) }
}

#[derive(Default)]
struct Counter { nums: usize, ops: usize, depth: usize, deepest: usize }
impl Visitor for Counter {
    fn visit_num(&mut self, _n: f64) { self.nums += 1; self.deepest = self.deepest.max(self.depth); }
    fn visit_bin(&mut self, _op: char, left: &dyn Expr, right: &dyn Expr) {
        self.ops += 1;
        self.depth += 1;
        left.accept(self);
        right.accept(self);
        self.depth -= 1;
    }
    fn visit_neg(&mut self, inner: &dyn Expr) { self.depth += 1; inner.accept(self); self.depth -= 1; }
}

struct Printer { out: String }
impl Visitor for Printer {
    fn visit_num(&mut self, n: f64) { self.out.push_str(&format!("{} ", n)); }
    fn visit_bin(&mut self, op: char, left: &dyn Expr, right: &dyn Expr) {
        left.accept(self);
        right.accept(self);
        self.out.push(op);
        self.out.push(' ');
    }
    fn visit_neg(&mut self, inner: &dyn Expr) { inner.accept(self); self.out.push_str("neg "); }
}

fn num(n: f64) -> Box<dyn Expr> { Box::new(Num(n)) }
fn bin(op: char, left: Box<dyn Expr>, right: Box<dyn Expr>) -> Box<dyn Expr> { Box::new(Bin { op, left, right }) }

fn parse(tokens: &[&str]) -> Option<Box<dyn Expr>> {
    let mut stack: Vec<Box<dyn Expr>> = Vec::new();
    for t in tokens {
        match *t {
            "+" | "-" | "*" | "/" => {
                let right = stack.pop()?;
                let left = stack.pop()?;
                stack.push(bin(t.chars().next().unwrap(), left, right));
            }
            "neg" => { let inner = stack.pop()?; stack.push(Box::new(Neg { inner })); }
            n => stack.push(num(n.parse().ok()?)),
        }
    }
    if stack.len() == 1 { stack.pop() } else { None }
}

fn main() {
    let tree = bin('+', num(1.0), bin('*', num(2.5), Box::new(Neg { inner: num(4.0) })));
    println!("{} = {}", tree.show(), tree.eval());
    let mut c = Counter::default();
    tree.accept(&mut c);
    println!("{} numbers, {} operators, depth {}", c.nums, c.ops, c.deepest);
    let mut p = Printer { out: String::new() };
    tree.accept(&mut p);
    println!("{}", p.out.trim());
    for text in ["1 2 +", "3 4 * neg 5 -", "1 +", "2 3", "8 2 /"] {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        match parse(&tokens) {
            Some(e) => println!("{} => {} = {}", text, e.show(), e.eval()),
            None => println!("{} => invalid", text),
        }
    }
}
