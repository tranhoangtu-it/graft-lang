use std::collections::HashMap;
use std::fmt;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point { pub x: f32, pub y: f32 }
impl Point { pub fn dist(&self, o: &Point) -> f32 { ((self.x - o.x).powi(2) + (self.y - o.y).powi(2)).sqrt() } }
#[derive(Debug, Clone)]
pub enum Shape { Circle { center: Point, radius: f32 }, Polygon(Vec<Point>), Rect { min: Point, max: Point } }
impl Shape {
    pub fn area(&self) -> f32 {
        match self {
            Shape::Circle { radius, .. } => std::f32::consts::PI * radius * radius,
            Shape::Polygon(pts) => {
                let n = pts.len();
                let mut s = 0.0;
                for i in 0..n { let (a, b) = (pts[i], pts[(i + 1) % n]); s += a.x * b.y - b.x * a.y; }
                s.abs() / 2.0
            }
            Shape::Rect { min, max } => (max.x - min.x) * (max.y - min.y),
        }
    }
    pub fn translate(&mut self, dx: f32, dy: f32) {
        match self {
            Shape::Circle { center, .. } => { center.x += dx; center.y += dy; }
            Shape::Polygon(pts) => pts.iter_mut().for_each(|p| { p.x += dx; p.y += dy; }),
            Shape::Rect { min, max } => for p in [min, max] { p.x += dx; p.y += dy; },
        }
    }
}
impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self { Shape::Circle { .. } => "circle", Shape::Polygon(p) if p.len() == 3 => "triangle", Shape::Polygon(_) => "polygon", Shape::Rect { .. } => "rect" };
        write!(f, "{name} of {:.3}", self.area())
    }
}
fn main() {
    let mut shapes = vec![
        Shape::Circle { center: Point { x: 0.0, y: 0.0 }, radius: 1.5 },
        Shape::Polygon(vec![Point { x: 0.0, y: 0.0 }, Point { x: 4.0, y: 0.0 }, Point { x: 0.0, y: 3.0 }]),
        Shape::Rect { min: Point { x: 1.0, y: 1.0 }, max: Point { x: 2.5, y: 3.0 } },
    ];
    for s in shapes.iter_mut() { s.translate(0.5, -0.25); }
    for s in &shapes { println!("{} {:?}", s, s); }
    let total: f32 = shapes.iter().map(Shape::area).sum();
    println!("{total} {:.1}", total);
    shapes.sort_by(|a, b| b.area().partial_cmp(&a.area()).unwrap());
    println!("{}", shapes.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(", "));
    println!("{}", Point { x: 1.0, y: 1.0 }.dist(&Point { x: 4.0, y: 5.5 }));
    let mut names: HashMap<String, f32> = HashMap::new();
    for s in &shapes { *names.entry(s.to_string().split(' ').next().unwrap().to_string()).or_insert(0.0) += s.area(); }
    println!("{:?}", names.get("rect"));
}
