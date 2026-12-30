use std::collections::*;
use std::ops::{Index, IndexMut};
#[derive(Debug, Default, Clone)]
struct Item {
    n: i32,
    next: Option<Box<Item>>,
    name: String,
}
#[derive(Debug)]
struct Bag<T> {
    all: Vec<T>,
    reads: usize,
    writes: usize,
}
impl<T> Bag<T> {
    fn new(all: Vec<T>) -> Self {
        Bag {
            all,
            reads: 0,
            writes: 0,
        }
    }
}
impl<T> Index<usize> for Bag<T> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        &self.all[i]
    }
}
impl<T> IndexMut<usize> for Bag<T> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        self.writes += 1;
        if i >= self.all.len() {
            panic!("no place {}", i)
        }
        &mut self.all[i]
    }
}
fn main() {
    let mut c = Bag::new(vec![
        Item {
            n: 1,
            next: None,
            name: "a".into(),
        },
        Item::default(),
    ]);
    c[0].n = 2;
    c[0].name.push('!');
    c[0].next = Some(Box::new(Item::default()));
    if let Some(x) = c[0].next.as_mut() {
        x.n = 7;
    }
    if let Some(x) = &mut c[0].next {
        x.name.push('q');
    }
    println!("{:?}", c);
    let t = c[0].next.take();
    println!("{:?} {:?}", t, c);
    let Item { n, name, .. } = &mut c[1];
    *n = 3;
    name.push('w');
    println!("{:?}", c);
    match &mut c[1] {
        Item { n: 3, name, .. } => name.push('3'),
        _ => {}
    }
    println!("{:?}", c);
}
