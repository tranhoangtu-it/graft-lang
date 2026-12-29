use std::fmt::{Debug, Display};

#[derive(Debug, Clone)]
pub struct Stack<T> { items: Vec<T> }

impl<T> Stack<T> {
    pub fn new() -> Self { Stack { items: Vec::new() } }
    pub fn push(&mut self, item: T) -> &mut Self { self.items.push(item); self }
    pub fn pop(&mut self) -> Option<T> { self.items.pop() }
    pub fn peek(&self) -> Option<&T> { self.items.last() }
    pub fn len(&self) -> usize { self.items.len() }
    pub fn is_empty(&self) -> bool { self.items.is_empty() }
}

impl<T> Default for Stack<T> {
    fn default() -> Self { Self::new() }
}

impl<T> IntoIterator for Stack<T> {
    type Item = T;
    type IntoIter = std::iter::Rev<std::vec::IntoIter<T>>;
    fn into_iter(self) -> Self::IntoIter { self.items.into_iter().rev() }
}

impl<T> FromIterator<T> for Stack<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut s = Stack::new();
        for x in iter { s.push(x); }
        s
    }
}

impl<T> Extend<T> for Stack<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        for x in iter { self.push(x); }
    }
}

fn describe<T: Debug + Display>(x: T) -> String where T: Clone { format!("{0} / {0:?}", x) }

fn largest<T: PartialOrd + Copy>(items: &[T]) -> Option<T> {
    let mut it = items.iter();
    let mut best = *it.next()?;
    for &x in it { if x > best { best = x; } }
    Some(best)
}

fn main() {
    let mut s: Stack<i32> = Stack::default();
    s.push(1).push(2).push(3);
    println!("{:?} {:?} {}", s.peek(), s.len(), s.is_empty());
    s.extend(vec![7, 8]);
    println!("{:?}", s.pop());
    for x in s.clone() { print!("{} ", x); }
    println!();
    let t: Stack<char> = "abc".chars().collect();
    println!("{:?}", t);
    println!("{} {}", describe("hi"), describe(1.5));
    println!("{:?} {:?} {:?}", largest(&[3, 9, 2]), largest(&[1.5, 0.5]), largest::<char>(&[]));
}
