#[derive(Debug, Clone)] struct Pt { x: f64, y: f64 } #[derive(Debug)] enum Shape { Rect { min: Pt, max: Pt }, Dot(Pt) }
impl Shape { fn shift(&mut self, dx: f64, dy: f64) { match self { Shape::Rect { min, max } => for p in [min, max] { p.x += dx; p.y += dy; }, Shape::Dot(p) => p.x += dx } } }
struct Pair { a: Vec<i32>, b: Vec<i32>, n: i32 }
impl Pair { fn both(&mut self, k: i32) { for v in [&mut self.a, &mut self.b] { v.push(k); v.sort(); self.n += 1; } } }
fn main() { let mut s = Shape::Rect { min: Pt { x: 0.0, y: 1.0 }, max: Pt { x: 2.0, y: 3.0 } }; s.shift(1.0, 0.5); println!("{s:?}"); let mut d = Shape::Dot(Pt { x: 1.0, y: 1.0 }); d.shift(2.0, 9.0); println!("{d:?}");
  let (mut a, mut b, mut c) = (1, 5, 9); for p in [&mut a, &mut b, &mut c] { if *p > 4 { *p *= 2; } else { *p -= 1; } } println!("{a} {b} {c}"); let mut p = Pair { a: vec![3], b: vec![1, 9], n: 0 }; p.both(2); println!("{:?} {:?} {}", p.a, p.b, p.n); let mut names = [String::from("x"), String::from("y")]; for n in &mut names { n.push('!'); } println!("{names:?}"); let (x, y) = (1, 2); for v in [x, y] { print!("{} ", v + 1); } println!(); }
