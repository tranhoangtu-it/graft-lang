use std::cmp::Ordering;
#[derive(PartialEq, Clone, Copy, Debug)]
struct Approx(f64);
impl PartialOrd for Approx {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> { if (self.0 - o.0).abs() < 0.5 { None } else { self.0.partial_cmp(&o.0) } }
}
#[derive(PartialEq, PartialOrd, Clone, Copy, Debug)]
struct Wrapped { v: f64 }
#[derive(PartialEq, PartialOrd, Clone, Debug)]
struct Row { name: String, score: f64, rank: i32 }
#[derive(PartialEq, PartialOrd, Clone, Copy, Debug)]
enum Shape { Dot, Circle(f64), Rect { w: f64, h: f64 } }
#[derive(PartialEq, PartialOrd, Clone, Copy, Debug)]
struct Outer { a: Approx, n: i32 }
fn all<T: PartialOrd>(a: T, b: T) -> String {
    format!("{} {} {} {} {} {} {:?}", a < b, a <= b, a > b, a >= b, a == b, a != b, a.partial_cmp(&b))
}
fn main() {
    let n = f64::NAN;
    println!("approx {}", all(Approx(1.0), Approx(1.2)));
    println!("approx {}", all(Approx(1.0), Approx(2.0)));
    println!("approx {}", all(Approx(2.0), Approx(1.0)));
    println!("approx {}", all(Approx(1.0), Approx(1.0)));
    println!("wrapped {}", all(Wrapped { v: n }, Wrapped { v: n }));
    println!("wrapped {}", all(Wrapped { v: n }, Wrapped { v: 1.0 }));
    println!("wrapped {}", all(Wrapped { v: 1.0 }, Wrapped { v: n }));
    println!("wrapped {}", all(Wrapped { v: 1.0 }, Wrapped { v: 2.0 }));
    println!("wrapped {}", all(Wrapped { v: 2.0 }, Wrapped { v: 2.0 }));
    println!("wrapped {}", all(Wrapped { v: 0.0 }, Wrapped { v: -0.0 }));
    let row = |name: &str, score: f64, rank: i32| Row { name: name.to_string(), score, rank };
    println!("row {}", all(row("a", n, 1), row("a", n, 2)));
    println!("row {}", all(row("a", n, 1), row("b", n, 0)));
    println!("row {}", all(row("b", 1.0, 1), row("a", n, 0)));
    println!("row {}", all(row("a", 1.0, 1), row("a", 1.0, 2)));
    println!("row {}", all(row("a", 1.0, 2), row("a", 1.0, 2)));
    println!("row {}", all(row("ab", 1.0, 2), row("a", 1.0, 2)));
    println!("row {}", all(row("a", 1.0, 2), row("c", 1.0, 2)));
    println!("shape {}", all(Shape::Circle(n), Shape::Circle(n)));
    println!("shape {}", all(Shape::Dot, Shape::Circle(n)));
    println!("shape {}", all(Shape::Rect { w: 1.0, h: n }, Shape::Rect { w: 1.0, h: 2.0 }));
    println!("shape {}", all(Shape::Rect { w: 1.0, h: n }, Shape::Rect { w: 2.0, h: 2.0 }));
    println!("shape {}", all(Shape::Rect { w: 1.0, h: 2.0 }, Shape::Circle(n)));
    println!("outer {}", all(Outer { a: Approx(1.0), n: 1 }, Outer { a: Approx(1.1), n: 2 }));
    println!("outer {}", all(Outer { a: Approx(1.0), n: 1 }, Outer { a: Approx(3.0), n: 0 }));
    println!("tuple {}", all((1.0, n), (1.0, n)));
    println!("tuple {}", all((1.0, n), (2.0, n)));
    println!("tuple {}", all((n, 1), (n, 2)));
    println!("tuple {}", all((1, 2.5), (1, 2.5)));
    println!("option {}", all(Some(n), Some(n)));
    println!("option {}", all(None, Some(n)));
    println!("option {}", all(Some(1.0), Some(n)));
    println!("option {}", all(Some(1.5), Some(1.5)));
    println!("array {}", all([n], [n]));
    println!("array {}", all([1.0, n], [1.0, 2.0]));
    println!("array {}", all([1.0, n], [0.5, 2.0]));
    println!("vec {}", all(vec![1.0, n], vec![1.0, n]));
    println!("vec {}", all(vec![1.0], vec![1.0, n]));
    println!("vec {}", all(vec![n, 1.0], vec![n]));
    println!("vec {}", all(vec![1.0, 2.0], vec![1.0, 2.0]));
    println!("vec {}", all(vec![Wrapped { v: n }], vec![Wrapped { v: n }]));
    println!("vec {}", all(vec![Some(Approx(1.0))], vec![Some(Approx(1.1))]));
    println!("float {}", all(n, n));
    println!("float {}", all(n, 1.0));
    println!("float {}", all(1.0f32, f32::NAN));
    println!("nested {}", all(Some((1, vec![n])), Some((1, vec![n]))));
    println!("nested {}", all(vec![(1, "a".to_string(), n)], vec![(1, "a".to_string(), 0.0)]));
    let mut list = vec![Wrapped { v: 3.0 }, Wrapped { v: 1.0 }, Wrapped { v: 2.0 }];
    list.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("{:?}", list);
    let xs = [Approx(1.0), Approx(5.0), Approx(3.0)];
    println!("{:?}", xs.iter().filter(|x| **x > Approx(2.0)).count());
    println!("{:?}", xs.iter().filter(|x| **x >= Approx(2.8)).count());
    println!("{:?}", xs.iter().filter(|x| **x <= Approx(3.2)).count());
    println!("{:?}", Approx(1.0).partial_cmp(&Approx(1.1)).is_none());
    println!("{:?}", Wrapped { v: n }.partial_cmp(&Wrapped { v: n }).map(|o| o as i32));
}
