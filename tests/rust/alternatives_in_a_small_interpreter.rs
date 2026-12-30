// Compare with rustc: alternatives in a small interpreter.
#![allow(unused)]
#[derive(Debug, Clone, PartialEq)]
enum Tok { Num(f64), Op(char), Id(String), Str(String), LP, RP, Eof }
#[derive(Debug, Clone)]
enum Node { Lit(i32), Bin { op: char, l: Box<Node>, r: Box<Node> }, Un(char, Box<Node>), Call(String, Vec<Node>), Let(String, Box<Node>) }
fn depth(n: &Node) -> usize { match n { Node::Lit(_) => 1, Node::Bin { l, r, .. } => 1 + depth(l).max(depth(r)), Node::Un(_, x) | Node::Let(_, x) => 1 + depth(x), Node::Call(_, args) => 1 + args.iter().map(depth).max().unwrap_or(0) } }
fn name(n: &Node) -> Option<&str> { match n { Node::Call(s, _) | Node::Let(s, _) => Some(s), _ => None } }
fn rename(n: &mut Node) { match n { Node::Call(s, _) | Node::Let(s, _) => s.push('_'), Node::Bin { l: x, .. } | Node::Un(_, x) => rename(x), Node::Lit(n) => *n += 1 } }
fn text(t: Tok) -> String { match t { Tok::Id(s) | Tok::Str(s) if s.len() > 2 => s, Tok::Id(s) | Tok::Str(s) => format!("<{s}>"), Tok::Op(c @ ('+' | '-')) => format!("add {c}"), Tok::Op(c) => c.to_string(), Tok::Num(n) => n.to_string(), Tok::LP | Tok::RP => "paren".into(), Tok::Eof => "eof".into() } }
fn merge(a: Option<i32>, b: Option<i32>) -> Option<i32> { match (a, b) { (Some(x), Some(y)) => Some(x + y), (Some(x), None) | (None, Some(x)) => Some(x), (None, None) => None } }
fn step(state: (u8, Option<char>)) -> &'static str { match state { (0, Some('a' | 'b')) | (1, None) => "one", (n, Some(c)) if n as char == c => "eq", (0 | 1, _) => "low", (_, Some(_)) => "some", _ => "none" } }
fn pick(v: Result<Option<i32>, Option<String>>) -> String { match v { Ok(Some(n)) if n > 5 => format!("big {n}"), Ok(Some(n)) => n.to_string(), Ok(None) | Err(None) => "nothing".into(), Err(Some(s)) => s } }
fn main() {
    let mut n = Node::Bin { op: '+', l: Box::new(Node::Un('-', Box::new(Node::Lit(1)))), r: Box::new(Node::Call("f".into(), vec![Node::Let("x".into(), Box::new(Node::Lit(2)))])) };
    println!("{} {:?}", depth(&n), name(&n));
    rename(&mut n);
    println!("{:?}", n);
    for t in [Tok::Num(1.5), Tok::Op('+'), Tok::Op('*'), Tok::Id("abc".into()), Tok::Str("a".into()), Tok::LP, Tok::RP, Tok::Eof] { println!("{}", text(t)); }
    println!("{:?} {:?} {:?} {:?}", merge(Some(1), Some(2)), merge(Some(1), None), merge(None, Some(3)), merge(None, None));
    for s in [(0, Some('a')), (1, None), (97, Some('a')), (0, None), (5, Some('x')), (5, None)] { println!("{}", step(s)); }
    let pairs = [(Some(1), Err::<i32, i32>(2)), (None, Ok(3))];
    for p in pairs { match p { (Some(a), Ok(b) | Err(b)) => println!("{a} {b}"), (None, Ok(b) | Err(b)) => println!("- {b}") } }
    let mut stack = vec![Tok::Id("q".into()), Tok::Str("r".into()), Tok::LP];
    stack.pop(); while let Some(Tok::Id(s) | Tok::Str(s)) = stack.pop() { println!("{s}"); }
    let x: Result<u8, u8> = Err(7);
    let (Ok(v) | Err(v)) = x;
    println!("{v}");
    let r = match x { Ok(v) | Err(v) => { let w = v * 2; w + 1 } };
    println!("{r}");
}
