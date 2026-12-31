use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
#[derive(Hash, PartialEq, Eq, Clone, Debug)]
enum Kind {
    A,
    B(u8),
    C { x: i32, y: String },
}
#[derive(Hash, PartialEq, Eq, Clone, Debug)]
struct Point {
    x: i32,
    y: i32,
}
fn hash_of<T: Hash>(t: &T) -> u64 {
    let mut h = DefaultHasher::new();
    t.hash(&mut h);
    h.finish()
}
fn main() {
    println!("{}", hash_of(&1u32));
    println!("{}", hash_of(&1i64));
    println!("{}", hash_of(&"hello"));
    println!("{}", hash_of(&String::from("hello")));
    println!("{}", hash_of(&Point { x: 1, y: -2 }));
    println!("{}", hash_of(&Kind::A));
    println!("{}", hash_of(&Kind::B(7)));
    println!(
        "{}",
        hash_of(&Kind::C {
            x: 5,
            y: "z".into()
        })
    );
    println!("{}", hash_of(&vec![1u8, 2, 3]));
    println!("{}", hash_of(&vec![1i32, 2, 3]));
    println!("{}", hash_of(&(1u8, 'c', true)));
    println!("{}", hash_of(&Some(3i32)));
    println!("{}", hash_of(&None::<i32>));
    println!("{}", hash_of(&[1u16, 2]));
    println!("{}", hash_of(&()));
    println!("{}", hash_of(&5usize) == hash_of(&5usize));
}
