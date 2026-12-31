use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt::Debug;
#[derive(Debug, Clone, Default, PartialEq)]
struct Position {
    x: f64,
    y: f64,
}
struct Circle {
    radius: f64,
}
struct Square {
    side: f64,
}
trait Shape {
    fn area(&self) -> f64;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}
impl Shape for Circle {
    fn area(&self) -> f64 {
        3.0 * self.radius * self.radius
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
impl Shape for Square {
    fn area(&self) -> f64 {
        self.side * self.side
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
fn describe(value: &dyn Any) -> String {
    if let Some(n) = value.downcast_ref::<i32>() {
        format!("i32 {n}")
    } else if let Some(s) = value.downcast_ref::<String>() {
        format!("text {s} of {}", s.len())
    } else if value.is::<Position>() {
        "a position".to_string()
    } else if let Some(v) = value.downcast_ref::<Vec<u8>>() {
        format!("bytes {v:?}")
    } else {
        "something".to_string()
    }
}
trait Component: Any + Debug {
    fn name(&self) -> &str;
}
#[derive(Debug)]
struct Hp(i32);
impl Component for Hp {
    fn name(&self) -> &str {
        "hp"
    }
}
fn kind<T: Any>(x: &T) -> &'static str {
    if TypeId::of::<T>() == TypeId::of::<i32>() {
        "int"
    } else if (x as &dyn Any).is::<f64>() {
        "float"
    } else {
        "other"
    }
}
fn main() {
    let things: Vec<Box<dyn Any>> = vec![
        Box::new(7),
        Box::new(String::from("seven")),
        Box::new(Position::default()),
        Box::new(vec![1u8, 2]),
        Box::new(7u8),
        Box::new(1.5),
    ];
    for t in &things {
        println!("{}", describe(t.as_ref()));
    }
    println!("{} {:?}", things.len(), things[0].downcast_ref::<i32>());
    let n = 5i32;
    println!("{}", describe(&n));
    let mut shapes: Vec<Box<dyn Shape>> = vec![
        Box::new(Circle { radius: 1.0 }),
        Box::new(Square { side: 2.0 }),
    ];
    for s in &shapes {
        if let Some(c) = s.as_any().downcast_ref::<Circle>() {
            println!("circle {}", c.radius);
        } else if let Some(q) = s.as_any().downcast_ref::<Square>() {
            println!("square {}", q.side);
        }
    }
    if let Some(c) = shapes[0].as_any_mut().downcast_mut::<Circle>() {
        c.radius = 4.0;
    }
    println!("{} {}", shapes[0].area(), shapes[1].as_any().is::<Circle>());
    let found = shapes.iter().filter(|s| s.as_any().is::<Square>()).count();
    println!("{found}");
    let found = shapes
        .iter()
        .find_map(|s| s.as_any().downcast_ref::<Square>())
        .map(|q| q.side);
    println!("{found:?}");
    let b: Box<dyn Any> = Box::new(String::from("own"));
    match b.downcast::<String>() {
        Ok(s) => println!("got {s}"),
        Err(_) => println!("no"),
    }
    let b: Box<dyn Any> = Box::new(5u8);
    match b.downcast::<String>() {
        Ok(s) => println!("got {s}"),
        Err(b) => println!("no, {:?}", b.downcast_ref::<u8>()),
    }
    let mut m: HashMap<TypeId, &str> = HashMap::new();
    m.insert(TypeId::of::<Circle>(), "circle");
    m.insert(TypeId::of::<Vec<i32>>(), "list");
    println!(
        "{:?} {:?} {:?}",
        m.get(&TypeId::of::<Circle>()),
        m.get(&TypeId::of::<Square>()),
        m[&TypeId::of::<Vec<i32>>()]
    );
    println!("{} {} {}", kind(&1i32), kind(&1.0f64), kind(&'c'));
    let hp = Hp(3);
    let any: &dyn Any = &hp;
    println!("{:?} {}", any.downcast_ref::<Hp>(), hp.name());
    println!("{:?}", things[0]);
}
