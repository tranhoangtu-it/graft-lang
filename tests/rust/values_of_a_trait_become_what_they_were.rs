use std::any::Any;
#[derive(Debug, Clone, PartialEq)]
struct Circle {
    radius: f64,
}
struct Square {
    side: f64,
    name: String,
}
trait Shape {
    fn as_any(&self) -> &dyn Any;
}
impl Shape for Circle {
    fn as_any(&self) -> &dyn Any {
        self
    }
}
impl Shape for Square {
    fn as_any(&self) -> &dyn Any {
        self
    }
}
fn only(shapes: &[Box<dyn Shape>]) -> Vec<&Circle> {
    shapes
        .iter()
        .filter_map(|s| s.as_any().downcast_ref::<Circle>())
        .collect()
}
struct Host {
    all: Vec<Box<dyn Shape>>,
}
impl Host {
    fn find<P: Shape + Any>(&self) -> Option<&P> {
        self.all.iter().find_map(|p| p.as_any().downcast_ref::<P>())
    }
    fn first(&self) -> Option<&Square> {
        for s in &self.all {
            if let Some(q) = s.as_any().downcast_ref::<Square>() {
                return Some(q);
            }
        }
        None
    }
}
fn main() {
    let shapes: Vec<Box<dyn Shape>> = vec![
        Box::new(Circle { radius: 1.0 }),
        Box::new(Square {
            side: 2.0,
            name: "sq".into(),
        }),
        Box::new(Circle { radius: 3.0 }),
    ];
    println!("{:?}", only(&shapes));
    let sum: f64 = shapes
        .iter()
        .filter_map(|s| s.as_any().downcast_ref::<Circle>())
        .map(|c| c.radius)
        .sum();
    println!("{sum}");
    let c = shapes[0].as_any().downcast_ref::<Circle>().cloned();
    println!("{c:?}");
    let c = shapes[2].as_any().downcast_ref::<Circle>().unwrap();
    println!("{}", c.radius);
    let Some(q) = shapes[1].as_any().downcast_ref::<Square>() else {
        return;
    };
    println!("{} {}", q.side, q.name);
    let h = Host { all: shapes };
    println!("{:?} {:?}", h.find::<Circle>(), h.first().map(|s| s.side));
    println!("{}", h.find::<Square>().map_or("none", |s| &s.name));
}
