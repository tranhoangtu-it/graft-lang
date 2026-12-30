// There is no copy of what has a function `drop`, also where it is behind a `dyn`: chains look at
// the elements where they are.
trait Shape {
    fn area(&self) -> i32;
}

struct Square(i32);

struct Named {
    s: String,
}

impl Shape for Square {
    fn area(&self) -> i32 {
        self.0 * self.0
    }
}

impl Shape for Named {
    fn area(&self) -> i32 {
        self.s.len() as i32
    }
}

impl Drop for Named {
    fn drop(&mut self) {
        println!("drop {}", self.s);
    }
}

fn named(s: &str) -> Box<dyn Shape> {
    Box::new(Named { s: s.to_string() })
}

fn main() {
    let v: Vec<Box<dyn Shape>> = vec![Box::new(Square(3)), named("ab"), named("abc")];
    for x in v.iter().filter(|x| x.area() > 1) {
        println!("{}", x.area());
    }
    for (i, x) in v.iter().enumerate().skip(1) {
        println!("{i} {}", x.area());
    }
    for x in v.iter().rev() {
        println!("{}", x.area());
    }
    println!("{:?}", v.iter().rev().map(|x| x.area()).collect::<Vec<_>>());
    println!("{:?}", v.iter().filter(|x| x.area() > 2).next().map(|x| x.area()));
    println!("{:?}", v.iter().max_by_key(|x| x.area()).map(|x| x.area()));
    println!("{:?}", v.first().map(|x| x.area()));
}
