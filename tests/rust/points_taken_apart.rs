// Compare with rustc: points taken apart.
#![allow(unused)]
#[derive(Debug, Clone, Copy, PartialEq)]
struct V2 { x: f64, y: f64 }
#[derive(Debug, Clone, Copy)]
struct Seg(V2, V2);
#[derive(Debug, Clone)]
struct Poly { name: String, pts: Vec<V2> }
impl From<(f64, f64)> for V2 { fn from((x, y): (f64, f64)) -> Self { V2 { x, y } } }
impl From<[f64; 2]> for V2 { fn from([x, y]: [f64; 2]) -> Self { Self { x, y } } }
impl std::ops::Add for V2 { type Output = V2; fn add(self, V2 { x, y }: V2) -> V2 { V2 { x: self.x + x, y: self.y + y } } }
impl std::ops::Sub for V2 { type Output = V2; fn sub(self, V2 { x, y }: V2) -> V2 { V2 { x: self.x - x, y: self.y - y } } }
impl std::ops::Mul<f64> for V2 { type Output = V2; fn mul(self, k: f64) -> V2 { let V2 { x, y } = self; V2 { x: x * k, y: y * k } } }
fn dot(V2 { x: a, y: b }: V2, V2 { x: c, y: d }: V2) -> f64 { a * c + b * d }
fn len(&Seg(a, b): &Seg) -> f64 { let d = b - a; dot(d, d).sqrt() }
fn mid(Seg(a, b): Seg) -> V2 { (a + b) * 0.5 }
fn area(Poly { pts, .. }: &Poly) -> f64 { pts.iter().zip(pts.iter().cycle().skip(1)).map(|(V2 { x: a, y: b }, V2 { x: c, y: d })| a * d - b * c).sum::<f64>() / 2.0 }
fn describe(p @ Poly { name, .. }: &Poly) -> String { format!("{name} has {} points, area {:.2}", p.pts.len(), area(p)) }
fn bounds(pts: &[V2]) -> Option<(V2, V2)> {
    let (&first, rest) = pts.split_first()?;
    Some(rest.iter().fold((first, first), |(V2 { x: ax, y: ay }, V2 { x: bx, y: by }), &V2 { x, y }| (V2 { x: ax.min(x), y: ay.min(y) }, V2 { x: bx.max(x), y: by.max(y) })))
}
fn main() {
    let s = Seg((0.0, 0.0).into(), [3.0, 4.0].into());
    println!("{} {:?}", len(&s), mid(s));
    let p = Poly { name: "tri".to_string(), pts: vec![V2::from((0.0, 0.0)), V2::from((4.0, 0.0)), V2::from([0.0, 3.0])] };
    println!("{}", describe(&p));
    println!("{:?} {:?}", bounds(&p.pts), bounds(&[]));
    let Poly { name, pts: mut points } = p;
    points.push(V2 { x: 9.0, y: 9.0 });
    let [V2 { x, .. }, .., last] = &points[..] else { return };
    println!("{name} {x} {last:?} {}", points.len());
}
