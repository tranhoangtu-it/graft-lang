#[derive(Debug)]
struct Node<T> {
    value: T,
    next: Option<Box<Node<T>>>,
}

#[derive(Debug)]
struct LinkedList<T> {
    head: Option<Box<Node<T>>>,
    len: usize,
}

impl<T: std::fmt::Debug + PartialOrd> LinkedList<T> {
    fn new() -> Self { LinkedList { head: None, len: 0 } }
    fn push_front(&mut self, value: T) {
        let old = self.head.take();
        self.head = Some(Box::new(Node { value, next: old }));
        self.len += 1;
    }
    fn push_back(&mut self, value: T) {
        let mut cur = &mut self.head;
        while let Some(node) = cur {
            cur = &mut node.next;
        }
        *cur = Some(Box::new(Node { value, next: None }));
        self.len += 1;
    }
    fn pop_front(&mut self) -> Option<T> {
        self.head.take().map(|node| {
            self.head = node.next;
            self.len -= 1;
            node.value
        })
    }
    fn peek(&self) -> Option<&T> { self.head.as_ref().map(|n| &n.value) }
    fn peek_mut(&mut self) -> Option<&mut T> { self.head.as_mut().map(|n| &mut n.value) }
    fn reverse(&mut self) {
        let mut prev = None;
        let mut cur = self.head.take();
        while let Some(mut node) = cur {
            cur = node.next.take();
            node.next = prev;
            prev = Some(node);
        }
        self.head = prev;
    }
    fn iter(&self) -> Iter<'_, T> { Iter { next: self.head.as_deref() } }
}

struct Iter<'a, T> {
    next: Option<&'a Node<T>>,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<Self::Item> {
        self.next.map(|node| {
            self.next = node.next.as_deref();
            &node.value
        })
    }
}

fn main() {
    let mut list = LinkedList::new();
    for i in 1..=3 { list.push_back(i * 10); }
    list.push_front(5);
    println!("{:?} len {}", list.iter().collect::<Vec<_>>(), list.len);
    list.reverse();
    if let Some(v) = list.peek_mut() { *v += 1; }
    println!("{:?} {:?}", list.peek(), list.iter().map(|x| x * 2).sum::<i32>());
    while let Some(x) = list.pop_front() { print!("{} ", x); }
    println!();
    println!("{:?}", list.pop_front());
    list.push_back(1);
    println!("{:#?}", list);
}
