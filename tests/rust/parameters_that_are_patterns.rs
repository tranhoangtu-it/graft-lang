// Compare with rustc: parameters that are patterns.
#![allow(unused)]
#[derive(Debug, Clone, Copy, PartialEq)]
struct Spot(i32, i32);
#[derive(Debug, Clone)]
struct State<const N: usize>([f64; N]);
struct Rgb { r: u8, g: u8, b: u8 }
struct World { w: i32 }
impl World {
    fn around(&self, Spot(x, y): Spot) -> Vec<Spot> {
        let mut v = vec![];
        for dx in -1..=1 { let n = Spot(x + dx, y); if n.0 >= 0 && n.0 < self.w { v.push(n); } }
        v
    }
    fn derivative(&self, _: f64, &State([x, y, z]): &State<3>) -> State<3> { State([y - x, z * 2.0, x * y]) }
    fn sum(self, &(a, b): &(i32, i32)) -> i32 { a + b + self.w }
}
impl From<[u8; 3]> for Rgb { fn from([r, g, b]: [u8; 3]) -> Self { Rgb { r, g, b } } }
fn luma(&Rgb { r, g, b }: &Rgb) -> u32 { r as u32 * 3 + g as u32 * 6 + b as u32 }
fn part(Rgb { r, .. }: Rgb, (a, .., b): (i32, i32, i32), k: i32) -> i32 { r as i32 + a + b + k }
fn name((first, second): (&str, &String), mut n: usize) -> String { n += 1; format!("{first}-{second}-{n}") }
fn dist(Spot(a, b): Spot, Spot(c, d): Spot) -> i32 { (a - c).abs() + (b - d).abs() }
fn both((mut a, b): (i32, i32)) -> i32 { a += b; a }
fn nested(((a, b), Spot(c, d)): ((i32, i32), Spot)) -> i32 { a * 1000 + b * 100 + c * 10 + d }
fn main() {
    let w = World { w: 3 };
    println!("{:?}", w.around(Spot(2, 1)));
    println!("{:?}", w.derivative(0.1, &State([1.0, 2.0, 3.0])));
    println!("{}", luma(&Rgb::from([1, 2, 3])));
    println!("{}", part(Rgb::from([9, 2, 3]), (1, 2, 3), 4));
    println!("{}", name(("a", &"b".to_string()), 4));
    println!("{}", dist(Spot(1, 2), Spot(4, 6)));
    println!("{}", both((3, 4)));
    println!("{}", nested(((1, 2), Spot(3, 4))));
    println!("{}", w.sum(&(4, 5)));
}
