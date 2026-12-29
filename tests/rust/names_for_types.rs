use std::collections::HashMap;
type Grid = Vec<Vec<char>>;
type Counts = HashMap<String, u32>;
struct Pt<T> { x: T, y: T }
impl<T: Copy> Pt<T> { fn new(x: T, y: T) -> Self { Pt { x, y } } fn sum(&self) -> T { if true { self.x } else { self.y } } }
type P32 = Pt<f32>;
type Res<T> = Result<T, String>;
fn parse(s: &str) -> Res<u8> { s.parse::<u8>().map_err(|e| e.to_string()) }
fn main() {
    let mut g = Grid::new(); g.push(vec!['a']); println!("{:?}", g);
    let mut c = Counts::new(); *c.entry("x".into()).or_insert(0) += 2; println!("{:?}", c);
    let p = P32::new(0.1, 0.2); println!("{}", p.sum());
    println!("{:?} {:?}", parse("7"), parse("300"));
    let d = Counts::default(); println!("{}", d.len());
}

