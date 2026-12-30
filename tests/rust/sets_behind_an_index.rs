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
    let mut c = Bag::new(vec![BTreeSet::from([3, 1, 2]), BTreeSet::new()]);
    println!("{:?}", c[0].pop_first());
    println!("{:?}", c[0].pop_last());
    c[1].insert(5);
    println!("{:?}", c[1].take(&5));
    c[1].extend([8, 9]);
    c[1].retain(|x| *x == 8);
    println!("{:?} {}", c[1].get(&8), c[0].contains(&2));
    println!("{:?}", c[1].remove(&8));
    println!("{:?}", c);
}
