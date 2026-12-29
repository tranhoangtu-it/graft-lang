// Shapes with sorting, filtering, grouping and generic helpers
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::fmt;

trait Shape: fmt::Debug {
    fn area(&self) -> f64;
    fn perimeter(&self) -> f64;
    fn kind(&self) -> &'static str;
    fn scale(&mut self, k: f64);
    fn is_larger(&self, other: &dyn Shape) -> bool { self.area() > other.area() }
}
#[derive(Debug, Clone)] struct Circle { radius: f64 }
#[derive(Debug, Clone)] struct Rectangle { width: f64, height: f64 }
#[derive(Debug, Clone)] struct Triangle { sides: [f64; 3] }

impl Shape for Circle {
    fn area(&self) -> f64 { PI * self.radius.powi(2) }
    fn perimeter(&self) -> f64 { 2.0 * PI * self.radius }
    fn kind(&self) -> &'static str { "circle" }
    fn scale(&mut self, k: f64) { self.radius *= k; }
}
impl Shape for Rectangle {
    fn area(&self) -> f64 { self.width * self.height }
    fn perimeter(&self) -> f64 { 2.0 * (self.width + self.height) }
    fn kind(&self) -> &'static str { if self.width == self.height { "square" } else { "rectangle" } }
    fn scale(&mut self, k: f64) { self.width *= k; self.height *= k; }
}
impl Shape for Triangle {
    fn area(&self) -> f64 { let [a, b, c] = self.sides; let s = (a + b + c) / 2.0; (s * (s - a) * (s - b) * (s - c)).sqrt() }
    fn perimeter(&self) -> f64 { self.sides.iter().sum() }
    fn kind(&self) -> &'static str { "triangle" }
    fn scale(&mut self, k: f64) { for s in self.sides.iter_mut() { *s *= k; } }
}
impl fmt::Display for dyn Shape {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{} of {:.2}", self.kind(), self.area()) }
}

fn by_area(a: &Box<dyn Shape>, b: &Box<dyn Shape>) -> Ordering { a.area().partial_cmp(&b.area()).unwrap_or(Ordering::Equal) }
fn largest<'a>(shapes: &'a [Box<dyn Shape>]) -> Option<&'a Box<dyn Shape>> { let mut best = shapes.first()?; for s in shapes { if by_area(best, s) == Ordering::Less { best = s; } } Some(best) }
fn total_area(shapes: &Vec<Box<dyn Shape>>) -> f64 { shapes.iter().map(|s| s.area()).sum() }
fn print_all(shapes: &[Box<dyn Shape>]) { for (i, s) in shapes.iter().enumerate() { println!("{}. {:<9} {:>8.3} {:>8.3}", i + 1, s.kind(), s.area(), s.perimeter()); } }

fn main() {
    let mut shapes: Vec<Box<dyn Shape>> = Vec::new();
    shapes.push(Box::new(Circle { radius: 1.5 }));
    shapes.push(Box::new(Rectangle { width: 3.0, height: 4.0 }));
    shapes.push(Box::new(Triangle { sides: [3.0, 4.0, 5.0] }));
    shapes.push(Box::new(Rectangle { width: 2.0, height: 2.0 }));
    print_all(&shapes);
    shapes.sort_by(|a, b| b.area().partial_cmp(&a.area()).unwrap());
    print_all(&shapes);
    if let Some(s) = largest(&shapes) { println!("largest: {}", s.kind()); }
    println!("total {:.4}", total_area(&shapes));
    for s in shapes.iter_mut() { if s.area() < 7.0 { s.scale(2.0); } }
    println!("total {:.4}", total_area(&shapes));
    let mut groups: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for s in &shapes { groups.entry(s.kind()).or_default().push((s.area() * 100.0).round() / 100.0); }
    println!("{:?}", groups);
    let small: Vec<&Box<dyn Shape>> = shapes.iter().filter(|s| s.perimeter() < 15.0).collect();
    println!("{}", small.len());
    println!("{}", shapes[0].is_larger(shapes[1].as_ref()));
    println!("{:?}", shapes[2]);
    println!("{}", shapes[1]);
    let (big, rest): (Vec<Box<dyn Shape>>, Vec<Box<dyn Shape>>) = shapes.into_iter().partition(|s| s.area() > 10.0);
    println!("{} {}", big.len(), rest.len());
    let any_square = big.iter().chain(rest.iter()).any(|s| s.kind() == "square");
    println!("{}", any_square);
}

