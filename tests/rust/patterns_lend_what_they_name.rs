// Compare with rustc: patterns lend what they name.
#![allow(unused)]
#[derive(Debug, Clone, PartialEq)]
enum Tree { Leaf(i32), Node(Vec<Tree>, String) }
#[derive(Debug, Clone)]
struct Acc { name: String, bal: i64, log: Vec<i64> }
fn sum(t: &Tree) -> i32 { match t { Tree::Leaf(n) => *n, Tree::Node(kids, _) => kids.iter().map(sum).sum() } }
fn bump(t: &mut Tree) { match t { Tree::Leaf(n) => *n += 1, Tree::Node(kids, name) => { name.push('!'); for k in kids { bump(k); } } } }
fn main() {
    let mut t = Tree::Node(vec![Tree::Leaf(1), Tree::Node(vec![Tree::Leaf(2)], "in".into())], "out".into());
    bump(&mut t);
    println!("{} {:?}", sum(&t), t);
    let pair = (1, "a".to_string());
    match &pair { (1, s) => println!("{s}"), &(n, ref s) => println!("{n}{s}") }
    match pair { (n, ref s) if n > 1 => println!("{s}"), (_, ref s) => println!("r {s}") }
    println!("{:?}", pair);
    let mut a = Acc { name: "a".into(), bal: 5, log: vec![] };
    match a { Acc { ref mut log, bal, .. } => { log.push(bal); } }
    { let Acc { bal, log, .. } = &mut a; *bal += 1; log.push(*bal); }
    if let Acc { bal: b @ 1..=9, ref name, .. } = a { println!("{b} {name}"); }
    println!("{:?}", a);
    let v = vec![Some(1), None, Some(3)];
    let mut it = v.iter().enumerate();
    while let Some((i, x)) = it.next() { if let &Some(n) = x { println!("{i} {n}"); } else if let None = x { println!("{i} none"); } }
    let r: Result<Option<i32>, String> = Ok(Some(3));
    if let Err(e) = &r { println!("{e}"); } else if let Ok(None) = r { println!("none"); } else if let Ok(Some(n)) = r { println!("n {n}"); } else { println!("?"); }
    let s = Some("text".to_string());
    match s { Some(ref t) if t.len() > 10 => println!("long"), Some(t) => println!("{t}"), None => {} }
    let mut o = Some(3);
    if let Some(ref mut x) = o { *x += 1; }
    if let Some(x) = &mut o { *x += 1; }
    if let Some(x) = o.as_mut() { *x += 1; }
    println!("{:?}", o);
    let mut p = (1, vec![1]);
    let (ref mut n, ref mut l) = p; *n += 1; l.push(*n);
    let (n, l) = &mut p; *n += 1; l.push(*n);
    println!("{:?}", p);
    let nested = Some(Some(Some(3)));
    if let Some(Some(Some(n))) = nested { println!("{n}"); }
    let words = ["a", "b"];
    let x = match words { [a, _] if a == "b" => 1, [_, b] if b == "b" => 2, _ => 3 };
    println!("{x}");
}
