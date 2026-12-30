// Compare with rustc: names for all of a pattern.
#![allow(unused)]
#[derive(Debug, Clone, PartialEq)]
enum Shape { Dot, Circle(u32), Rect { w: u32, h: u32 }, Named(String, u32) }
#[derive(Debug, Clone, Copy, PartialEq)]
struct Point { x: i32, y: i32 }
fn a(n: u32) -> String { match n { z @ 0 => format!("z{z}"), s @ (1 | 2) => format!("s{s}"), m @ 3..=9 => format!("m{m}"), b => format!("b{b}") } }
fn b(v: &[i32]) -> String { match v { [] => "empty".into(), all @ [first, ..] if all.len() > 2 => format!("{} from {first}", all.len()), all @ [_] => format!("one {all:?}"), [a, rest @ ..] => format!("{a} {rest:?}") } }
fn c(p: Option<Point>) -> String { match p { Some(p @ Point { x: 0, .. }) => format!("on y {p:?}"), Some(p @ Point { x, y: 0 }) => format!("on x {p:?} {x}"), Some(p) => format!("{p:?}"), None => "none".into() } }
fn d(s: Shape) -> Shape { match s { s @ Shape::Dot => s, c @ Shape::Circle(0..=9) => c, Shape::Circle(r) => Shape::Circle(r / 2), r @ Shape::Rect { .. } => r, n @ Shape::Named(..) => n } }
fn e(n: Option<u32>) -> u32 { match n { Some(n @ 0) => n + 1, Some(n @ 1..=99) => n * 3, Some(n) => n * 2, None => 7 } }
fn f(s: &Shape) -> String { match s { whole @ Shape::Named(name, n) => format!("{whole:?} {name} {n}"), whole @ (Shape::Dot | Shape::Circle(_)) => format!("{whole:?}"), other => format!("other {other:?}") } }
fn main() {
    for n in [0, 1, 2, 5, 10] { println!("{}", a(n)); }
    for v in [&[][..], &[1], &[1, 2], &[1, 2, 3]] { println!("{}", b(v)); }
    for p in [None, Some(Point { x: 0, y: 1 }), Some(Point { x: 1, y: 0 }), Some(Point { x: 1, y: 1 })] { println!("{}", c(p)); }
    for s in [Shape::Dot, Shape::Circle(3), Shape::Circle(30), Shape::Rect { w: 1, h: 2 }, Shape::Named("n".into(), 3)] { println!("{}", f(&s)); println!("{:?}", d(s)); }
    println!("{} {} {}", e(Some(0)), e(Some(4)), e(None));
    if let Some(n @ (1 | 3)) = Some(3) { println!("{n}"); }
    if let whole @ Some(_) = Some(3) { println!("{whole:?}"); }
    let p @ Point { x, .. } = Point { x: 5, y: 6 };
    println!("{p:?} {x}");
    let pair @ (l, r) = (1, 2);
    println!("{pair:?} {l} {r}");
    let ref q @ Point { ref y, .. } = p;
    println!("{q:?} {y}");
    let mut stack = vec![1, 2, 3];
    while let Some(top @ 2..=9) = stack.pop() { println!("{top}"); }
    println!("{:?}", [(1, 2), (3, 4)].iter().map(|p @ (a, _)| format!("{p:?}{a}")).collect::<Vec<_>>());
    println!("{}", matches!(Some(4), Some(n @ 1..=9) if n % 2 == 0));
    for whole @ (a, b) in [(1, 2)] { println!("{whole:?}{a}{b}"); }
    let Some(k @ 1..=5) = Some(4) else { return };
    println!("{k}");
}
