#[derive(Debug, Clone)]
struct ListNode<T> {
    val: T,
    next: Option<Box<ListNode<T>>>,
}

#[derive(Debug)]
struct Stack<T> {
    head: Option<Box<ListNode<T>>>,
    len: usize,
}

impl<T: std::fmt::Debug + Clone> Stack<T> {
    fn new() -> Self {
        Stack { head: None, len: 0 }
    }
    fn push(&mut self, val: T) {
        let old = self.head.take();
        self.head = Some(Box::new(ListNode { val, next: old }));
        self.len += 1;
    }
    fn pop(&mut self) -> Option<T> {
        self.head.take().map(|node| {
            self.head = node.next;
            self.len -= 1;
            node.val
        })
    }
    fn peek(&self) -> Option<&T> {
        self.head.as_ref().map(|node| &node.val)
    }
    fn peek_mut(&mut self) -> Option<&mut T> {
        self.head.as_mut().map(|node| &mut node.val)
    }
    fn reverse(&mut self) {
        let mut prev: Option<Box<ListNode<T>>> = None;
        let mut cur = self.head.take();
        while let Some(mut node) = cur {
            cur = node.next.take();
            node.next = prev;
            prev = Some(node);
        }
        self.head = prev;
    }
    fn to_vec(&self) -> Vec<T> {
        let mut out = Vec::new();
        let mut cur = &self.head;
        while let Some(node) = cur {
            out.push(node.val.clone());
            cur = &node.next;
        }
        out
    }
    fn iter(&self) -> Iter<'_, T> {
        Iter { next: self.head.as_deref() }
    }
}

struct Iter<'a, T> {
    next: Option<&'a ListNode<T>>,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<Self::Item> {
        self.next.map(|node| {
            self.next = node.next.as_deref();
            &node.val
        })
    }
}

fn merge(a: Option<Box<ListNode<i32>>>, b: Option<Box<ListNode<i32>>>) -> Option<Box<ListNode<i32>>> {
    match (a, b) {
        (None, r) => r,
        (l, None) => l,
        (Some(mut l), Some(mut r)) => {
            if l.val <= r.val {
                l.next = merge(l.next.take(), Some(r));
                Some(l)
            } else {
                r.next = merge(Some(l), r.next.take());
                Some(r)
            }
        }
    }
}

fn from_vec(v: &[i32]) -> Option<Box<ListNode<i32>>> {
    let mut head = None;
    for &x in v.iter().rev() {
        head = Some(Box::new(ListNode { val: x, next: head }));
    }
    head
}

fn main() {
    let mut s = Stack::new();
    for i in 1..=4 {
        s.push(i * 10);
    }
    println!("{:?} len {}", s.to_vec(), s.len);
    println!("{:?} {:?}", s.pop(), s.peek());
    if let Some(top) = s.peek_mut() {
        *top += 5;
    }
    println!("{:?}", s.to_vec());
    s.reverse();
    println!("{:?}", s.to_vec());
    let total: i32 = s.iter().sum();
    println!("total {}", total);
    for x in s.iter() {
        print!("{} ", x);
    }
    println!();
    let doubled: Vec<i32> = s.iter().map(|x| x * 2).collect();
    println!("{:?}", doubled);
    let merged = merge(from_vec(&[1, 4, 6]), from_vec(&[2, 3, 7, 8]));
    let mut cur = merged.as_ref();
    while let Some(node) = cur {
        print!("{} -> ", node.val);
        cur = node.next.as_ref();
    }
    println!("nil");
    while let Some(x) = s.pop() {
        print!("{} ", x);
    }
    println!("{:?} {}", s.pop(), s.len);
}