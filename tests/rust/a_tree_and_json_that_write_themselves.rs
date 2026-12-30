use std::fmt::{self, Display, Formatter, Write};
#[derive(Debug)] enum Tree { Leaf(i32), Node(String, Vec<Tree>) }
impl Tree {
    fn render(&self, f: &mut Formatter<'_>, depth: usize) -> fmt::Result {
        for _ in 0..depth { write!(f, "  ")?; }
        match self {
            Tree::Leaf(n) => writeln!(f, "- {n}"),
            Tree::Node(name, kids) => { writeln!(f, "+ {}", name)?; for k in kids { k.render(f, depth + 1)?; } Ok(()) }
        }
    }
    fn size(&self) -> usize { match self { Tree::Leaf(_) => 1, Tree::Node(_, k) => 1 + k.iter().map(|t| t.size()).sum::<usize>() } }
}
impl Display for Tree { fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result { self.render(f, 0) } }
fn sep(f: &mut fmt::Formatter, i: usize) -> fmt::Result { if i > 0 { f.write_str(", ")?; } Ok(()) }
fn quoted(f: &mut fmt::Formatter<'_>, s: &str) -> fmt::Result { f.write_char('"')?; for c in s.chars() { match c { '"' => f.write_str("\\\"")?, '\n' => f.write_str("\\n")?, c => f.write_char(c)? } } f.write_char('"') }
enum Json { Null, Bool(bool), Num(f64), Str(String), Arr(Vec<Json>), Obj(Vec<(String, Json)>) }
impl fmt::Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Json::Null => write!(f, "null"), Json::Bool(b) => write!(f, "{}", b), Json::Num(n) => write!(f, "{}", n),
            Json::Str(s) => quoted(f, s),
            Json::Arr(v) => { f.write_char('[')?; for (i, x) in v.iter().enumerate() { sep(f, i)?; write!(f, "{}", x)?; } f.write_char(']') }
            Json::Obj(m) => { write!(f, "{{")?; for (i, (k, v)) in m.iter().enumerate() { sep(f, i)?; quoted(f, k)?; write!(f, ": {v}")?; } write!(f, "}}") }
        }
    }
}
fn main() {
    let t = Tree::Node("root".into(), vec![Tree::Leaf(1), Tree::Node("in".into(), vec![Tree::Leaf(2), Tree::Leaf(3)])]);
    print!("{}", t); println!("{}", t.size());
    let j = Json::Obj(vec![("a".into(), Json::Arr(vec![Json::Null, Json::Bool(true), Json::Num(1.5)])), ("b\"".into(), Json::Str("x\ny".into()))]);
    println!("{}", j); println!("{:?}", j.to_string().len());
    let mut s = String::new(); write!(s, "{}", j).unwrap(); s.write_char('!').unwrap(); s.write_str("?").unwrap(); println!("{}", s);
}