use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
struct Counting {
    sum: u64,
    calls: u32,
}
impl Hasher for Counting {
    fn finish(&self) -> u64 {
        self.sum.rotate_left(7) ^ self.calls as u64
    }
    fn write(&mut self, bytes: &[u8]) {
        self.calls += 1;
        for b in bytes {
            self.sum = self.sum.wrapping_mul(31).wrapping_add(u64::from(*b));
        }
    }
    fn write_u32(&mut self, n: u32) {
        self.calls += 100;
        self.sum = self.sum.wrapping_add(n as u64);
    }
}
#[derive(Hash)]
struct P {
    id: u32,
    name: &'static str,
    tags: Vec<u16>,
    more: Option<i32>,
}
fn run<T: Hash>(x: &T) -> (u64, u64) {
    let mut c = Counting { sum: 0, calls: 0 };
    x.hash(&mut c);
    let mut d = DefaultHasher::new();
    x.hash(&mut d);
    (c.finish(), d.finish())
}
fn main() {
    println!(
        "{:?}",
        run(&P {
            id: 7,
            name: "x",
            tags: vec![1, 2],
            more: Some(-3)
        })
    );
    println!("{:?}", run(&(1u8, "a", 'z')));
    println!("{:?}", run(&vec!["a".to_string(), "b".to_string()]));
    println!("{:?}", run(&[Some(1u32), None]));
    let mut c = Counting { sum: 1, calls: 0 };
    c.write_u32(5);
    c.write_i32(-5);
    c.write_u8(3);
    c.write(b"ab");
    println!("{} {}", c.finish(), c.calls);
    "s".hash(&mut c);
    Hash::hash(&1u64, &mut c);
    println!("{}", c.finish());
}
