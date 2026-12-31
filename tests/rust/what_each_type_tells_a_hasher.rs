use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::hash::{Hash, Hasher};
#[derive(Hash)]
struct Unit;
#[derive(Hash)]
struct Wrapper(u8);
#[derive(Hash)]
enum Only {
    One(u16),
}
#[derive(Hash)]
enum Numbered {
    A = 5,
    B = 9,
}
#[derive(Hash)]
struct Deep {
    a: Option<Vec<u8>>,
    b: (i8, i16),
    c: Box<Wrapper>,
    d: [u32; 3],
    e: Result<u8, String>,
    f: bool,
    g: char,
    h: u128,
    i: isize,
}
fn h<T: Hash + ?Sized>(t: &T) -> u64 {
    let mut s = DefaultHasher::new();
    t.hash(&mut s);
    s.finish()
}
fn main() {
    println!("{}", h(&Unit));
    println!("{}", h(&Wrapper(3)));
    println!("{}", h(&Only::One(3)));
    println!("{} {}", h(&Numbered::A), h(&Numbered::B));
    let d = Deep {
        a: Some(vec![1, 2]),
        b: (-1, -300),
        c: Box::new(Wrapper(1)),
        d: [1, 2, 3],
        e: Err("x".into()),
        f: true,
        g: 'é',
        h: 1 << 100,
        i: -5,
    };
    println!("{}", h(&d));
    let m: BTreeMap<u32, &str> = [(1, "a"), (2, "b")].into_iter().collect();
    println!("{}", h(&m));
    let s: BTreeSet<char> = "hello".chars().collect();
    println!("{}", h(&s));
    let q: VecDeque<i32> = (1..4).collect();
    println!("{}", h(&q));
    println!("{}", h("text"));
    println!("{}", h(&["a", "b"][..]));
    println!("{}", h(&std::cmp::Ordering::Less));
    let mut s = DefaultHasher::new();
    s.write(b"abc");
    s.write_u8(1);
    s.write_u32(2);
    s.write_u64(3);
    s.write_usize(4);
    s.write_i32(-1);
    s.write_u16(9);
    s.write_i64(-7);
    println!("{} {}", s.finish(), s.finish());
    let mut a = DefaultHasher::default();
    (1u8, 2u8).hash(&mut a);
    1u8.hash(&mut a);
    let b = a.clone();
    println!("{} {}", a.finish(), a.finish() == b.finish());
}
