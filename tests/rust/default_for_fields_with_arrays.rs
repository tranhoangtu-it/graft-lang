use std::collections::HashMap;
#[derive(Debug)]
struct A {
    v: [i32; 3],
    m: HashMap<u8, i32>,
    o: Option<[u8; 2]>,
    t: ([u8; 2], u8),
    w: Vec<[u8; 2]>,
}
fn mk() -> A {
    A {
        v: Default::default(),
        m: Default::default(),
        o: Default::default(),
        t: Default::default(),
        w: Default::default(),
    }
}
fn later() -> B {
    B {
        v: Default::default(),
        k: Default::default(),
    }
}
#[derive(Debug)]
struct C {
    v: Vec<i32>,
}
#[derive(Debug)]
struct B {
    v: Vec<i32>,
    k: ([bool; 2], [String; 2]),
}
#[derive(Debug)]
struct G<T> {
    items: [Vec<T>; 2],
    n: [T; 2],
}
impl<T: Default + Copy> G<T> {
    fn new() -> Self {
        Self {
            items: Default::default(),
            n: Default::default(),
        }
    }
}
fn main() {
    println!(
        "{:?} {:?} {:?}",
        mk(),
        later(),
        C {
            v: Default::default()
        }
    );
    let mut g = G::<u8>::new();
    g.items[1].push(4);
    println!("{g:?}");
}
