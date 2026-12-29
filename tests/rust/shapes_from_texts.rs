use std::error::Error;
use std::fmt;

trait Shape {
    fn area(&self) -> f64;
    fn grow(&mut self, by: f64) -> f64;
    fn name(&self) -> String { "shape".to_string() }
}

#[derive(Clone)]
struct Square { side: f64 }
struct Circle { r: f64 }

impl Shape for Square {
    fn area(&self) -> f64 { self.side * self.side }
    fn grow(&mut self, by: f64) -> f64 { self.side += by; self.side }
    fn name(&self) -> String { format!("square {}", self.side) }
}
impl Shape for Circle {
    fn area(&self) -> f64 { 3.0 * self.r * self.r }
    fn grow(&mut self, by: f64) -> f64 { self.r *= by; self.r }
}

#[derive(Debug)]
enum ShapeError { Empty, TooBig(f64), Number(std::num::ParseFloatError) }
impl fmt::Display for ShapeError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ShapeError::Empty => write!(f, "nothing given"),
            ShapeError::TooBig(x) => write!(f, "{} is too big", x),
            ShapeError::Number(e) => write!(f, "no number: {}", e),
        }
    }
}
impl Error for ShapeError {}
impl From<std::num::ParseFloatError> for ShapeError {
    fn from(e: std::num::ParseFloatError) -> Self { ShapeError::Number(e) }
}

fn read(text: &str) -> Result<Box<dyn Shape>, ShapeError> {
    let (kind, size) = text.split_once(' ').ok_or(ShapeError::Empty)?;
    let size: f64 = size.parse()?;
    if size > 100.0 { return Err(ShapeError::TooBig(size)); }
    if kind == "square" { return Ok(Box::new(Square { side: size })); }
    Ok(Box::new(Circle { r: size }))
}

fn total(texts: &[&str]) -> Result<f64, Box<dyn Error>> {
    let mut sum = 0.0;
    for t in texts { sum += read(t)?.area(); }
    if sum > 1000.0 { return Err("too much altogether".into()); }
    Ok(sum)
}

struct Shelf { shapes: Vec<Box<dyn Shape>>, special: Option<Box<dyn Shape>> }
impl Shelf {
    fn largest(&self) -> Option<&Box<dyn Shape>> {
        self.shapes.iter().max_by(|a, b| a.area().partial_cmp(&b.area()).unwrap())
    }
    fn get_mut(&mut self, i: usize) -> Option<&mut Box<dyn Shape>> { self.shapes.get_mut(i) }
    fn names(&self) -> impl Iterator<Item = String> + '_ { self.shapes.iter().map(|s| s.name()) }
}

struct Growing { shape: Square, left: u32 }
impl Iterator for Growing {
    type Item = Box<dyn Shape>;
    fn next(&mut self) -> Option<Box<dyn Shape>> {
        if self.left == 0 { return None; }
        self.left -= 1;
        self.shape.grow(1.0);
        Some(Box::new(self.shape.clone()))
    }
}

fn first_over<T: Shape>(shapes: &[T], limit: f64) -> Option<&T> { shapes.iter().find(|s| s.area() > limit) }

fn main() {
    println!("{:?}", total(&["square 2", "circle 1"]).map_err(|e| e.to_string()));
    println!("{:?}", total(&["square 2", "circle x"]).map_err(|e| e.to_string()));
    println!("{:?}", total(&["square"]).map_err(|e| e.to_string()));
    println!("{:?}", total(&["square 101"]).map_err(|e| e.to_string()));
    println!("{:?}", total(&["square 40"]).map_err(|e| e.to_string()));
    if let Err(e) = read("circle 500") { println!("{} / {:?}", e, e); }
    let mut shelf = Shelf { shapes: vec![Box::new(Square { side: 3.0 }), Box::new(Circle { r: 2.0 })], special: None };
    if let Some(s) = shelf.get_mut(0) { println!("grown to {}", s.grow(0.5)); }
    if let Some(s) = shelf.get_mut(7) { s.grow(0.5); } else { println!("none there"); }
    println!("{:?}", shelf.names().collect::<Vec<_>>());
    println!("{}", shelf.largest().map(|s| s.name()).unwrap_or_default());
    shelf.special = Some(Box::new(Circle { r: 1.0 }));
    if let Some(s) = shelf.special.as_mut() { s.grow(4.0); }
    println!("{}", shelf.special.as_ref().map_or(0.0, |s| s.area()));
    for s in shelf.shapes.iter_mut() { println!("{}", s.as_mut().grow(2.0)); }
    for s in (Growing { shape: Square { side: 1.0 }, left: 3 }) { print!("{} ", s.area()); }
    println!();
    let all: Vec<Box<dyn Shape>> = Growing { shape: Square { side: 0.0 }, left: 4 }.filter(|s| s.area() > 1.5).collect();
    println!("{} {}", all.len(), all.iter().map(|s| s.area()).sum::<f64>());
    let squares = [Square { side: 1.0 }, Square { side: 2.0 }, Square { side: 3.0 }];
    println!("{:?}", first_over(&squares, 2.0).map(|s| s.name()));
}
