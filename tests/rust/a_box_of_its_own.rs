use std::fmt;
use std::ops::{Deref, DerefMut};
struct MyBox<T>(T);
impl<T> MyBox<T> {
    fn new(x: T) -> MyBox<T> {
        MyBox(x)
    }
}
impl<T> Deref for MyBox<T> {
    type Target = T;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl<T> DerefMut for MyBox<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}
impl<T: fmt::Display> fmt::Display for MyBox<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}]", self.0)
    }
}
fn hello(name: &str) {
    println!("Hello, {name}!");
}
fn main() {
    let x = 5;
    let y = MyBox::new(x);
    assert_eq!(5, *y);
    println!("{} {}", *y + 1, y);
    let m = MyBox::new(String::from("Rust"));
    hello(&m);
    println!("{} {} {}", m, *m, m.len());
    let mut n = MyBox::new(vec![1, 2, 3]);
    n.push(4);
    n[0] = 9;
    println!("{:?} {}", *n, n.iter().sum::<i32>());
    let total: i32 = n.iter().map(|x| x * 2).sum();
    println!("{} {:?}", total, n.first());
    *n = vec![7];
    println!("{:?}", n.last());
    let mut k = MyBox::new(10);
    *k += 5;
    *k -= 1;
    println!("{}", *k);
    let c = *k;
    println!("{}", c);
}
