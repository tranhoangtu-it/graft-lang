use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::fmt;
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq)]
struct Vec2 { x: f64, y: f64 }
impl Add for Vec2 { type Output = Vec2; fn add(self, o: Vec2) -> Vec2 { Vec2 { x: self.x + o.x, y: self.y + o.y } } }
impl Sub for Vec2 { type Output = Self; fn sub(self, o: Self) -> Self::Output { Vec2 { x: self.x - o.x, y: self.y - o.y } } }
impl Mul<f64> for Vec2 { type Output = Vec2; fn mul(self, k: f64) -> Vec2 { Vec2 { x: self.x * k, y: self.y * k } } }
impl Neg for Vec2 { type Output = Vec2; fn neg(self) -> Vec2 { Vec2 { x: -self.x, y: -self.y } } }
impl fmt::Display for Vec2 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "({:.1}, {:.1})", self.x, self.y) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct State { cost: u32, name: String }
impl Ord for State {
    fn cmp(&self, other: &Self) -> Ordering { other.cost.cmp(&self.cost).then_with(|| self.name.cmp(&other.name)) }
}
impl PartialOrd for State { fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) } }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Meters(u32);
#[derive(Debug, Clone, PartialEq)]
struct Pair(String, Vec<i32>);
#[derive(Debug, Default, Clone)]
struct Unit;

#[derive(Debug, Clone, Default)]
struct Config { name: String, size: usize, tags: Vec<String>, ratio: f64, on: bool, parent: Option<String> }

#[derive(Debug, Clone, PartialEq)]
enum Token { Num(f64), Op(char), End }
use Token::*;

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Num(n) if *n < 0.0 => write!(f, "<{}>", n),
            Num(n) => write!(f, "{}", n),
            Op(c) => { write!(f, "[")?; write!(f, "{}", c)?; f.write_str("]") }
            End => Ok(()),
        }
    }
}

trait Shape {
    const SIDES: u32;
    fn area(&self) -> f64;
    fn describe(&self) -> String { format!("area {:.2} with {} sides", self.area(), Self::SIDES) }
}
struct Square(f64);
struct Tri { a: f64, h: f64 }
impl Shape for Square { const SIDES: u32 = 4; fn area(&self) -> f64 { self.0 * self.0 } }
impl Shape for Tri { const SIDES: u32 = 3; fn area(&self) -> f64 { self.a * self.h / 2.0 }
    fn describe(&self) -> String { "a triangle".to_string() } }

const W: usize = 4;
const H: usize = 3;

fn total(grid: &[[u8; W]; H]) -> u32 { grid.iter().map(|r| r.iter().map(|&c| c as u32).sum::<u32>()).sum() }

fn apply<F>(n: i32, f: F) -> i32 where F: Fn(i32) -> i32 { f(f(n)) }
fn each(v: &[i32], mut f: impl FnMut(i32)) { for &x in v { f(x) } }
fn evens<'a>(v: &'a [i32]) -> impl Iterator<Item = &'a i32> + 'a { v.iter().filter(|x| *x % 2 == 0) }
fn label<S: Into<String>>(s: S) -> String { let mut t: String = s.into(); t.push('!'); t }
fn dist((x1, y1): (i32, i32), (x2, y2): (i32, i32)) -> i32 { (x1 - x2).abs() + (y1 - y2).abs() }

fn main() {
    let a = Vec2 { x: 1.0, y: 2.0 };
    let b = Vec2 { x: 0.5, ..a };
    println!("{} {} {} {:?}", a + b, (a - b) * 3.0, -a, a + b * 2.0);
    let mut heap = BinaryHeap::new();
    for (c, n) in [(5, "e"), (1, "a"), (3, "c"), (1, "b")] { heap.push(State { cost: c, name: n.to_string() }); }
    while let Some(State { cost, name }) = heap.pop() { print!("{}{} ", name, cost); }
    println!();
    let m = Meters(5);
    println!("{:?} {} {} {:?}", m, m.0 + 1, Meters(3) < m, [Meters(9), Meters(2)].iter().max().unwrap());
    let mut p = Pair("x".into(), vec![1]);
    p.1.push(2); p.0.push('y');
    let Pair(s, v) = &p;
    println!("{} {:?} {:?} {:?}", s, v, p, Unit);
    let c = Config { name: "n".to_string(), size: 3, ..Default::default() };
    let d = Config { ratio: 0.5, ..c.clone() };
    println!("{:?}\n{:?}", c, d);
    for t in [Num(1.5), Num(-2.0), Op('+'), End] { print!("{} ", t); }
    println!("| {:?}", Token::Num(3.0));
    println!("{} / {} / {}", Square(2.0).describe(), Tri { a: 1.0, h: 2.0 }.describe(), Square::SIDES);
    let mut grid = [[0u8; W]; H];
    grid[1][2] = 7; grid[2][3] = 1;
    println!("{}", total(&grid));
    println!("{} {}", apply(3, |x| x * 2), label("hey"));
    let mut sum = 0;
    each(&[1, 2, 3], |x| sum += x);
    println!("{} {:?}", sum, evens(&[1, 2, 3, 4]).collect::<Vec<_>>());
    println!("{}", dist((1, 2), (4, 6)));
    for n in [0, 3, 42, 100] {
        let what = match n { 0 => "zero".to_string(), k @ 1..=9 => format!("digit {k}"), k @ (42 | 43) => format!("answer {}", k), k => format!("many {k}") };
        println!("{what}");
    }
    let text = "one \
                two
three";
    println!("{text} {}", r"raw \n");
    let x = { let y = 3; y * y };
    fn helper(n: i32) -> i32 { const K: i32 = 10; n * K }
    println!("{} {}", x, helper(4));
    println!("{:?}", ["a", "b"].iter().map(|s| s.to_string()).map(String::from).collect::<Vec<String>>());
    let nested = vec![Some(1), None, Some(3)];
    println!("{:?} {}", nested.iter().flatten().collect::<Vec<_>>(), nested.iter().filter(|x| x.is_some()).count());
}
