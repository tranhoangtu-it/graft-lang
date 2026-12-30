mod store {
    use std::mem::{replace, swap, take};
    #[derive(Debug, Default)]
    pub struct Slot {
        pub name: String,
        pub items: Vec<i32>,
    }
    pub fn rename(s: &mut Slot, name: &str) -> String {
        replace(&mut s.name, name.to_string())
    }
    pub fn drain(s: &mut Slot) -> Vec<i32> {
        take(&mut s.items)
    }
    pub fn flip(a: &mut Slot, b: &mut Slot) {
        swap(a, b)
    }
}
fn replace(a: i32, b: i32) -> i32 {
    a - b
}
fn take(v: &[i32]) -> usize {
    v.len()
}
fn main() {
    let mut a = store::Slot {
        name: "a".into(),
        items: vec![1, 2],
    };
    let mut b = store::Slot::default();
    println!("{} {}", store::rename(&mut a, "z"), a.name);
    store::flip(&mut a, &mut b);
    println!("{:?} {:?}", a, b);
    println!(
        "{:?} {:?} {} {}",
        store::drain(&mut b),
        b.items,
        replace(5, 3),
        take(&[1, 2, 3])
    );
}
