#[derive(Debug)]
struct Node<T> { value: T, next: Option<Box<Node<T>>> }

#[derive(Debug)]
struct Stack<T> { head: Option<Box<Node<T>>>, len: usize }

impl<T: std::fmt::Debug> Stack<T> {
    pub fn new() -> Self { Stack { head: None, len: 0 } }
    pub fn push(&mut self, value: T) {
        let old = self.head.take();
        self.head = Some(Box::new(Node { value, next: old }));
        self.len += 1;
    }
    pub fn pop(&mut self) -> Option<T> {
        self.head.take().map(|node| { self.head = node.next; self.len -= 1; node.value })
    }
    pub fn peek(&self) -> Option<&T> { self.head.as_ref().map(|n| &n.value) }
    pub fn peek_mut(&mut self) -> Option<&mut T> { self.head.as_mut().map(|n| &mut n.value) }
    pub fn reverse(&mut self) {
        let mut prev: Option<Box<Node<T>>> = None;
        let mut current = self.head.take();
        while let Some(mut node) = current { current = node.next.take(); node.next = prev; prev = Some(node); }
        self.head = prev;
    }
    pub fn iter(&self) -> Iter<'_, T> { Iter { next: self.head.as_deref() } }
}

struct Iter<'a, T> { next: Option<&'a Node<T>> }
impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<Self::Item> {
        self.next.map(|node| { self.next = node.next.as_deref(); &node.value })
    }
}

fn main() {
    let mut s = Stack::new();
    for i in 1..=4 { s.push(i * 10); }
    println!("{:?} {:?}", s.peek(), s.len);
    if let Some(top) = s.peek_mut() { *top += 2; }
    println!("{:?}", s.pop());
    s.reverse();
    let all: Vec<_> = s.iter().map(|x| x + 1).collect();
    println!("{:?}", all);
    for x in s.iter() { print!("{} ", x); }
    println!();
    let mut count = 0;
    let mut cur = &s.head;
    while let Some(node) = cur { count += 1; cur = &node.next; }
    println!("{} {:?}", count, s);
    while let Some(x) = s.pop() { print!("{x};"); }
    println!("{:?}", s.pop());
}
