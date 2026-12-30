use std::ops::{Index, IndexMut};
#[derive(Debug, Clone)]
struct Stack<T> {
    items: Vec<T>,
}
impl<T> IntoIterator for Stack<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}
impl<'a, T> IntoIterator for &'a Stack<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}
impl<'a, T> IntoIterator for &'a mut Stack<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter_mut()
    }
}
impl<T> Index<usize> for Stack<T> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        &self.items[i]
    }
}
impl<T> IndexMut<usize> for Stack<T> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        &mut self.items[i]
    }
}
struct Config {
    pairs: Vec<(String, i32)>,
}
impl Index<&str> for Config {
    type Output = i32;
    fn index(&self, k: &str) -> &i32 {
        &self
            .pairs
            .iter()
            .find(|(n, _)| n == k)
            .expect("no such key")
            .1
    }
}
fn main() {
    let mut s = Stack {
        items: vec![1, 2, 3],
    };
    for x in &mut s {
        *x *= 10;
    }
    for x in &s {
        print!("{} ", x);
    }
    println!();
    s[1] += 5;
    println!("{} {}", s[1], s[2]);
    println!("{}", s.clone().into_iter().map(|x| x + 1).sum::<i32>());
    let total: i32 = (&s).into_iter().sum();
    println!("{}", total);
    for x in s {
        print!("{} ", x);
    }
    println!();
    let c = Config {
        pairs: vec![("a".into(), 1), ("b".into(), 2)],
    };
    println!("{}", c["a"] + c["b"]);
}
