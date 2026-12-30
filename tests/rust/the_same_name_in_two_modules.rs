struct Point {
    x: i32,
}
fn show() -> &'static str {
    "root"
}
const LIMIT: i32 = 1;
mod a {
    pub struct Point {
        pub x: f64,
    }
    pub fn show() -> &'static str {
        "a"
    }
    pub const LIMIT: i32 = 10;
    impl Point {
        pub fn new() -> Point {
            Point { x: 1.5 }
        }
        pub fn get(&self) -> f64 {
            self.x
        }
    }
    pub fn both() -> String {
        format!("{}{}{}", show(), super::show(), crate::b::show())
    }
    pub fn sum() -> i32 {
        LIMIT + super::LIMIT + super::b::LIMIT
    }
}
mod b {
    pub struct Point(pub String);
    pub fn show() -> &'static str {
        "b"
    }
    pub const LIMIT: i32 = 100;
    impl Point {
        pub fn get(&self) -> &str {
            &self.0
        }
    }
}
impl Point {
    fn get(&self) -> i32 {
        self.x
    }
}
fn main() {
    let p = Point { x: 1 };
    let q = a::Point::new();
    let r = b::Point("t".to_string());
    println!("{} {} {}", p.get(), q.get(), r.get());
    println!("{} {} {} {}", show(), a::show(), b::show(), a::both());
    println!("{} {} {} {}", LIMIT, a::LIMIT, b::LIMIT, a::sum());
    println!("{} {:.1} {}", p.x, q.x, r.0);
}
