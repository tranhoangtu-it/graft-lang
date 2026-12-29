trait Visitor {
    type Out;
    fn number(&mut self, n: i64) -> Self::Out;
    fn binary(&mut self, op: Op, l: &Node, r: &Node) -> Self::Out;
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op { Add, Mul }

enum Node {
    Number(i64),
    Binary(Op, Box<Node>, Box<Node>),
}

impl Node {
    fn accept<V: Visitor>(&self, v: &mut V) -> V::Out {
        match self {
            Node::Number(n) => v.number(*n),
            Node::Binary(op, l, r) => v.binary(*op, l, r),
        }
    }
}

struct Eval;
impl Visitor for Eval {
    type Out = i64;
    fn number(&mut self, n: i64) -> i64 { n }
    fn binary(&mut self, op: Op, l: &Node, r: &Node) -> i64 {
        let (a, b) = (l.accept(self), r.accept(self));
        match op { Op::Add => a + b, Op::Mul => a * b }
    }
}

struct Show { depth: usize }
impl Visitor for Show {
    type Out = String;
    fn number(&mut self, n: i64) -> String { n.to_string() }
    fn binary(&mut self, op: Op, l: &Node, r: &Node) -> String {
        self.depth += 1;
        let sign = if op == Op::Add { "+" } else { "*" };
        format!("({} {} {})", l.accept(self), sign, r.accept(self))
    }
}

fn main() {
    let tree = Node::Binary(
        Op::Add,
        Box::new(Node::Number(2)),
        Box::new(Node::Binary(Op::Mul, Box::new(Node::Number(3)), Box::new(Node::Number(4)))),
    );
    let mut show = Show { depth: 0 };
    println!("{} = {}", tree.accept(&mut show), tree.accept(&mut Eval));
    println!("depth {}", show.depth);
}
