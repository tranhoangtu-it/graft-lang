use std::fmt;

#[derive(Debug, PartialEq, Clone)]
struct ListNode<T> {
    val: T,
    next: Option<Box<ListNode<T>>>,
}

#[derive(Debug, PartialEq, Clone)]
struct List<T> {
    head: Option<Box<ListNode<T>>>,
    len: usize,
}

impl<T: Clone + PartialOrd + fmt::Display> List<T> {
    fn new() -> Self {
        List { head: None, len: 0 }
    }

    fn from_slice(items: &[T]) -> Self {
        let mut list = List::new();
        for item in items.iter().rev() {
            list.push_front(item.clone());
        }
        list
    }

    fn push_front(&mut self, val: T) {
        let old = self.head.take();
        self.head = Some(Box::new(ListNode { val, next: old }));
        self.len += 1;
    }

    fn push_back(&mut self, val: T) {
        let mut cur = &mut self.head;
        while let Some(node) = cur {
            cur = &mut node.next;
        }
        *cur = Some(Box::new(ListNode { val, next: None }));
        self.len += 1;
    }

    fn pop_front(&mut self) -> Option<T> {
        self.head.take().map(|node| {
            self.head = node.next;
            self.len -= 1;
            node.val
        })
    }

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

    fn reversed_recursive(
        node: Option<Box<ListNode<T>>>,
        acc: Option<Box<ListNode<T>>>,
    ) -> Option<Box<ListNode<T>>> {
        match node {
            None => acc,
            Some(mut n) => {
                let rest = n.next.take();
                n.next = acc;
                Self::reversed_recursive(rest, Some(n))
            }
        }
    }

    fn iter(&self) -> Iter<'_, T> {
        Iter {
            next: self.head.as_deref(),
        }
    }

    fn remove_if<F: Fn(&T) -> bool>(&mut self, pred: F) -> usize {
        let mut removed = 0;
        let mut cur = &mut self.head;
        loop {
            match cur {
                None => break,
                Some(node) if pred(&node.val) => {
                    *cur = node.next.take();
                    removed += 1;
                }
                Some(node) => cur = &mut node.next,
            }
        }
        self.len -= removed;
        removed
    }

    fn insert_sorted(&mut self, val: T) {
        let mut cur = &mut self.head;
        while cur.as_ref().map_or(false, |n| n.val < val) {
            cur = &mut cur.as_mut().unwrap().next;
        }
        let rest = cur.take();
        *cur = Some(Box::new(ListNode { val, next: rest }));
        self.len += 1;
    }

    fn merge_sorted(a: List<T>, b: List<T>) -> List<T> {
        let mut out = List::new();
        let (mut x, mut y) = (a.head, b.head);
        let mut tail = &mut out.head;
        loop {
            let take_x = match (&x, &y) {
                (Some(p), Some(q)) => p.val <= q.val,
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (None, None) => break,
            };
            let source = if take_x { &mut x } else { &mut y };
            let mut node = source.take().unwrap();
            *source = node.next.take();
            *tail = Some(node);
            tail = &mut tail.as_mut().unwrap().next;
            out.len += 1;
        }
        out
    }

    fn middle(&self) -> Option<&T> {
        let (mut slow, mut fast) = (self.head.as_deref(), self.head.as_deref());
        while let Some(f) = fast.and_then(|n| n.next.as_deref()) {
            slow = slow.and_then(|n| n.next.as_deref());
            fast = f.next.as_deref();
        }
        slow.map(|n| &n.val)
    }
}

struct Iter<'a, T> {
    next: Option<&'a ListNode<T>>,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> {
        self.next.map(|node| {
            self.next = node.next.as_deref();
            &node.val
        })
    }
}

impl<T: Clone + PartialOrd + fmt::Display> fmt::Display for List<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let parts: Vec<String> = self.iter().map(|v| v.to_string()).collect();
        write!(f, "[{}]", parts.join(" -> "))
    }
}

fn main() {
    let mut list = List::from_slice(&[1, 2, 3, 4, 5]);
    println!("{} len={} middle={:?}", list, list.len, list.middle());
    list.reverse();
    println!("reversed {}", list);
    list.push_back(0);
    list.push_front(6);
    println!("{} len={} middle={:?}", list, list.len, list.middle());
    list.head = List::reversed_recursive(list.head.take(), None);
    println!("recursive {}", list);
    println!(
        "pop {:?} {:?} -> {}",
        list.pop_front(),
        list.pop_front(),
        list
    );
    let removed = list.remove_if(|v| v % 2 == 0);
    println!("removed {} evens -> {} len={}", removed, list, list.len);
    println!(
        "sum={} max={:?} doubled={:?}",
        list.iter().sum::<i32>(),
        list.iter().max(),
        list.iter().map(|v| v * 2).collect::<Vec<_>>()
    );

    let mut sorted = List::new();
    for v in [5, 1, 4, 1, 9, 2, 6] {
        sorted.insert_sorted(v);
    }
    println!("sorted {}", sorted);
    let merged = List::merge_sorted(sorted.clone(), List::from_slice(&[0, 3, 3, 7, 10, 11]));
    println!("merged {} len={}", merged, merged.len);
    println!(
        "{}",
        merged
            .iter()
            .zip(merged.iter().skip(1))
            .all(|(a, b)| a <= b)
    );

    let mut words = List::from_slice(&[
        "delta".to_string(),
        "alpha".to_string(),
        "charlie".to_string(),
    ]);
    words.insert_sorted("bravo".to_string());
    words.reverse();
    println!("{} {:?}", words, words.middle());
    let empty: List<f64> = List::new();
    println!("{} {:?} {}", empty, empty.middle(), empty == List::new());
    let mut one = List::from_slice(&[2.5]);
    one.reverse();
    println!("{} {:?}", one, one);
    let mut big = List::new();
    for i in 0..5000 {
        big.push_front(i);
    }
    big.reverse();
    println!(
        "{} {:?} {:?}",
        big.len,
        big.iter().nth(4321),
        big.iter().last()
    );
    println!("{}", List::from_slice(&[1, 2]) == List::from_slice(&[1, 2]));
}
