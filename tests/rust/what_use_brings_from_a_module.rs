mod geo {
    pub fn area(w: f64, h: f64) -> f64 {
        w * h
    }
    pub fn scale(x: f64) -> f64 {
        x * FACTOR
    }
    pub const FACTOR: f64 = 1.5;
    pub enum Dir {
        Up,
        Down,
        Left(i32),
    }
    pub struct Unit;
    impl Unit {
        pub fn one(&self) -> i32 {
            1
        }
    }
}
use geo::area;
use geo::scale as grow;
use geo::*;
fn run(d: Dir) -> i32 {
    use geo::Dir::*;
    match d {
        Up => 1,
        Down => -1,
        Left(n) => n,
    }
}
fn main() {
    let area = area(2.0, 3.0);
    println!("{}", area);
    println!("{area:.2} {}", grow(area));
    let f = scale;
    println!("{} {}", f(2.0), FACTOR);
    println!("{} {} {}", run(Dir::Up), run(Dir::Down), run(Dir::Left(7)));
    println!("{}", Unit.one());
    {
        use self::geo::Dir as D;
        let d = D::Left(3);
        if let D::Left(n) = d {
            println!("{n}");
        }
    }
    let v: Vec<f64> = vec![1.0, 2.0].into_iter().map(geo::scale).collect();
    println!("{:?}", v);
}
