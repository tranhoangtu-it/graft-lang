mod m {
    pub fn size(v: &[i32]) -> usize {
        v.len()
    }
    pub fn unit() -> i32 {
        1
    }
}
use m::*;
fn area(size: usize, unit: i32) -> i32 {
    size as i32 * unit
}
fn pick((size, unit): (usize, i32)) -> i32 {
    size as i32 + unit
}
struct B {
    size: usize,
}
impl B {
    fn new(size: usize) -> B {
        B { size }
    }
    fn size(&self) -> usize {
        self.size
    }
    fn full(&self, v: &[i32]) -> bool {
        size(v) >= self.size()
    }
}
fn main() {
    println!("{} {}", area(size(&[1, 2]), unit()), pick((3, 4)));
    let b = B::new(2);
    println!("{} {} {}", b.size(), b.full(&[1]), b.full(&[1, 2]));
}
