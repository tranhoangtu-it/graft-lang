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
    let mut c = Bag::new(vec![Some(1), None, Some(3)]);
    let a = c[0].take();
    println!("{:?} {:?}", a, c);
    let b = c[2].replace(9);
    println!("{:?} {:?}", b, c);
    *c[1].get_or_insert(4) += 1;
    println!("{:?}", c);
    if let Some(x) = c[2].as_mut() {
        *x += 1;
    }
    println!("{:?}", c);
    if let Some(x) = &mut c[2] {
        *x += 1;
    }
    println!("{:?}", c);
    c[1].insert(70);
    println!("{:?}", c);
    c[0].get_or_insert_with(|| 5);
    println!("{:?}", c);
}
