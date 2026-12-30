use std::rc::Rc;
#[derive(Debug, PartialEq)]
struct Named { id: u32, name: String, tags: Vec<String> }
impl Clone for Named {
    fn clone(&self) -> Self { Named { id: self.id, name: self.name.clone(), tags: self.tags.clone() } }
}
#[derive(Debug)]
struct Pair(u32, String);
impl Clone for Pair { fn clone(&self) -> Self { Pair(self.0, self.1.clone()) } }
#[derive(Debug, Copy)]
struct Point { x: i32, y: i32 }
impl Clone for Point { fn clone(&self) -> Self { *self } }
#[derive(Debug)]
enum Shape { Dot, Label(String), Rect { w: i32, h: i32 }, Both(Point, String) }
impl Clone for Shape {
    fn clone(&self) -> Self {
        match self {
            Shape::Dot => Shape::Dot,
            Shape::Label(s) => Shape::Label(s.clone()),
            Shape::Rect { w, h } => Shape::Rect { w: *w, h: *h },
            Shape::Both(p, s) => Shape::Both(*p, s.clone()),
        }
    }
}
#[derive(Debug)]
struct Stack<T> { items: Vec<T>, limit: usize }
impl<T: Clone> Clone for Stack<T> {
    fn clone(&self) -> Self { Self { items: self.items.clone(), limit: self.limit } }
}
#[derive(Debug)]
struct Shared { inner: Rc<Named>, count: usize }
impl Clone for Shared {
    fn clone(&self) -> Self { Shared { inner: Rc::clone(&self.inner), count: self.count } }
}
#[derive(Debug, Clone)]
struct Around { named: Named, shape: Shape, stack: Stack<Pair> }
fn main() {
    let n = Named { id: 1, name: "n".to_string(), tags: vec!["t".to_string()] };
    let m = n.clone();
    println!("{:?} {}", m, m == n);
    println!("{:?}", vec![n.clone(), m].clone());
    println!("{:?}", Some(n.clone()).clone());
    println!("{:?}", Pair(2, "p".to_string()).clone());
    let p = Point { x: 1, y: 2 };
    let q = p;
    println!("{:?} {:?} {:?}", p, q, p.clone());
    let shapes = vec![Shape::Dot, Shape::Label("l".to_string()), Shape::Rect { w: 1, h: 2 }, Shape::Both(p, "b".to_string())];
    println!("{:?}", shapes.clone());
    println!("{:?}", shapes.iter().cloned().rev().collect::<Vec<_>>());
    let s = Stack { items: vec![Pair(1, "a".to_string())], limit: 4 };
    let a = Around { named: n.clone(), shape: shapes[1].clone(), stack: s.clone() };
    println!("{:?}", a.clone());
    let sh = Shared { inner: Rc::new(n), count: 1 };
    println!("{:?}", sh.clone());
    println!("{:?}", vec![s; 2]);
    println!("{:?}", [Pair(3, "x".to_string())].to_vec());
}
