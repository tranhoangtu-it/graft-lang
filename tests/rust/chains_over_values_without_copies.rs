use std::sync::Mutex;
struct D(i64);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
trait Shape { fn area(&self) -> i64; }
struct Sq(i64);
impl Shape for Sq { fn area(&self) -> i64 { self.0 * self.0 } }
fn main() {
    let ds: Vec<D> = (1..5).map(D).collect();
    println!("{}", ds.iter().filter(|d| d.0 > 2).count());
    println!("{:?}", ds.iter().filter(|d| d.0 > 1).map(|d| d.0 * 2).max());
    println!("{:?}", ds.iter().rev().filter(|d| d.0 > 1).map(|d| d.0 * 2).take(1).collect::<Vec<_>>());
    println!("{:?}", ds.iter().skip(1).step_by(2).map(|d| d.0).sum::<i64>());
    println!("{:?}", ds.iter().enumerate().map(|(i, d)| i as i64 * d.0).collect::<Vec<_>>());
    println!("{:?}", ds.iter().zip(ds.iter().skip(1)).map(|(a, b)| a.0 * b.0).collect::<Vec<_>>());
    println!("{}", ds.iter().take(3).all(|d| d.0 < 4));
    let shapes: Vec<Box<dyn Shape>> = vec![Box::new(Sq(3)), Box::new(Sq(1)), Box::new(Sq(2))];
    println!("{:?}", shapes.iter().filter(|s| s.area() > 1).map(|s| s.area()).collect::<Vec<_>>());
    println!("{:?}", shapes.iter().enumerate().map(|(i, s)| i as i64 + s.area()).max());
    println!("{:?}", shapes.iter().rev().map(|s| s.area()).collect::<Vec<_>>());
    let locks = vec![Mutex::new(1), Mutex::new(2), Mutex::new(3)];
    println!("{}", locks.iter().filter(|m| *m.lock().unwrap() > 1).map(|m| *m.lock().unwrap()).sum::<i32>());
    println!("{}", locks.iter().skip(1).map(|m| *m.lock().unwrap()).sum::<i32>());
}
