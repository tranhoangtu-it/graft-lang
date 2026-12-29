use std::collections::HashMap;
use std::fmt;

trait Shape {
    fn area(&self) -> f64;
    fn name(&self) -> String { "shape".to_string() }
    fn grow(&mut self, by: f64);
    fn corners(&self) -> (i32, i32, i32) { (0, 1, 2) }
}

#[derive(Debug, Clone)]
struct Circle { r: f64 }
#[derive(Debug, Clone)]
struct Rect { w: f64, h: f64, label: String }
struct Unit;

impl Shape for Circle {
    fn area(&self) -> f64 { 3.0 * self.r * self.r }
    fn grow(&mut self, by: f64) { self.r += by; }
}
impl Shape for Rect {
    fn area(&self) -> f64 { self.w * self.h }
    fn name(&self) -> String { format!("rect {}", self.label) }
    fn grow(&mut self, by: f64) { self.w += by; self.h += by; self.label.push('!'); }
    fn corners(&self) -> (i32, i32, i32) { (4, 5, 6) }
}
impl Shape for Unit {
    fn area(&self) -> f64 { 1.0 }
    fn grow(&mut self, _by: f64) {}
}

fn describe(s: &dyn Shape) -> String { format!("{} {:.2} {:?}", s.name(), s.area(), s.corners()) }
fn grow_all(shapes: &mut Vec<Box<dyn Shape>>, by: f64) { for s in shapes.iter_mut() { s.grow(by); } }
fn grow_one(s: &mut dyn Shape) { s.grow(0.5); s.grow(0.5); }
fn make(kind: &str) -> Box<dyn Shape> {
    match kind {
        "circle" => Box::new(Circle { r: 1.0 }),
        "rect" => Box::new(Rect { w: 1.0, h: 2.0, label: String::from("made") }),
        _ => Box::new(Unit),
    }
}
fn maybe(kind: &str) -> Option<Box<dyn Shape>> { if kind.is_empty() { None } else { Some(make(kind)) } }

struct Scene { main: Box<dyn Shape>, others: Vec<Box<dyn Shape>>, back: Option<Box<dyn Shape>> }

fn main() {
    let mut shapes: Vec<Box<dyn Shape>> = vec![
        Box::new(Circle { r: 2.0 }),
        Box::new(Rect { w: 2.0, h: 3.0, label: "a".to_string() }),
        Box::new(Unit),
    ];
    for s in &shapes { println!("{}", describe(s.as_ref())); }
    grow_all(&mut shapes, 1.0);
    for s in shapes.iter() { println!("{}", describe(&**s)); }
    let total: f64 = shapes.iter().map(|s| s.area()).sum();
    println!("total {:.2}", total);
    shapes.push(make("rect"));
    shapes.push(make("circle"));
    println!("{}", shapes.len());
    let last = shapes.pop().unwrap();
    println!("{}", last.name());
    let first = shapes.remove(0);
    println!("{} {}", first.name(), first.area());
    shapes[0] = Box::new(Circle { r: 9.0 });
    println!("{}", shapes[0].area());
    let mut c = Circle { r: 1.0 };
    grow_one(&mut c);
    println!("{:?} {}", c, describe(&c));
    let mut r = Rect { w: 1.0, h: 1.0, label: "x".into() };
    grow_one(&mut r);
    println!("{:?} {}", r, describe(&r));
    let mut scene = Scene { main: make("circle"), others: vec![make("rect")], back: maybe("unit") };
    scene.main.grow(1.0);
    scene.others.push(Box::new(Circle { r: 4.0 }));
    if let Some(b) = &scene.back { println!("back {}", b.name()); }
    if let Some(b) = scene.back.take() { println!("took {}", b.area()); }
    println!("{}", scene.back.is_none());
    println!("{} {}", scene.main.area(), scene.others.iter().map(|s| s.name()).collect::<Vec<_>>().join(","));
    scene.main = Box::new(Unit);
    println!("{}", scene.main.area());
    let mut by_name: HashMap<String, Box<dyn Shape>> = HashMap::new();
    by_name.insert("one".to_string(), Box::new(Circle { r: 1.0 }));
    by_name.insert("two".to_string(), make("rect"));
    if let Some(s) = by_name.get("one") { println!("{}", s.area()); }
    if let Some(s) = by_name.get_mut("two") { s.grow(3.0); println!("{} {}", s.area(), s.name()); }
    println!("{}", by_name["two"].area());
    let picked: &dyn Shape = if shapes.len() > 1 { &c } else { &r };
    println!("{}", picked.name());
    let s: &dyn Shape = &c;
    println!("{}", s.area());
    let biggest = shapes.iter().max_by(|a, b| a.area().partial_cmp(&b.area()).unwrap()).unwrap();
    println!("{}", biggest.area());
}
