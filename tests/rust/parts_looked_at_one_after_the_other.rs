use std::cell::{Cell, RefCell};
use std::rc::Rc;

// `rest = &rest[1..]` looks at another part of the same list: nothing in it is copied, so no
// owner is counted twice, a cell in it is the one of the list, and what ends does so in time.
struct Job {
    id: i32,
}

impl Drop for Job {
    fn drop(&mut self) {
        println!("job {} closed", self.id);
    }
}

fn found_and_dropped() {
    let jobs: Vec<Rc<Job>> = (1..4).map(|id| Rc::new(Job { id })).collect();
    let mut rest = &jobs[..];
    while rest[0].id < 2 {
        rest = &rest[1..];
    }
    println!("found {}", rest[0].id);
    drop(jobs);
    println!("all closed");
}

fn one_owner_left() {
    let list = vec![Rc::new(String::from("a")), Rc::new(String::from("b"))];
    let keep = Rc::clone(&list[1]);
    let mut v = &list[..];
    while v.len() > 1 {
        v = &v[1..];
    }
    println!("{} {}", v[0], Rc::strong_count(&v[0]));
    drop(list);
    println!("{}", Rc::try_unwrap(keep).is_ok());
}

fn counts(mut v: &[Rc<i32>]) -> Vec<usize> {
    let mut all = Vec::new();
    while !v.is_empty() {
        all.push(Rc::strong_count(&v[0]));
        let mine = Rc::clone(&v[0]);
        all.push(Rc::strong_count(&mine));
        v = &v[1..];
    }
    all
}

fn bump(mut v: &[Cell<i32>]) {
    while !v.is_empty() {
        v[0].set(v[0].get() + v.len() as i32);
        v = &v[1..];
    }
}

fn add(mut v: &[Rc<RefCell<i32>>]) {
    while !v.is_empty() {
        *v[0].borrow_mut() += v.len() as i32;
        v = &v[1..];
    }
}

// What is in the list has a `drop` and no copy.
fn sum(mut v: &[Job]) -> i32 {
    let mut s = 0;
    while !v.is_empty() {
        s = s * 10 + v[0].id;
        v = &v[1..];
    }
    s
}

fn two_that_follow_each_other() {
    let v: Vec<String> = (0..6).map(|i| format!("s{}", i)).collect();
    let mut a = &v[..];
    let mut b = &v[1..];
    for _ in 0..2 {
        b = a;
        a = &a[1..];
    }
    println!("{:?} {:?}", a, b);
    b = &b[2..];
    a = b;
    b = &b[..1];
    let others: Vec<String> = (0..50).map(|i| format!("x{}", i)).collect();
    println!("{:?} {:?} {}", a, b, others.len());
}

fn longest(words: &[String]) -> &String {
    let mut rest = words;
    let mut best = &rest[0];
    while rest.len() > 1 {
        rest = &rest[1..];
        if rest[0].len() > best.len() {
            best = &rest[0];
        }
    }
    best
}

fn rows_of_a_table() {
    let table = vec![vec![1, 2], vec![3], vec![]];
    let mut rows = &table[..];
    let mut row = &rows[0][..];
    let mut seen = vec![];
    loop {
        while !row.is_empty() {
            seen.push(row[0]);
            row = &row[1..];
        }
        rows = &rows[1..];
        if rows.is_empty() {
            break;
        }
        row = &rows[0];
    }
    println!("{:?}", seen);
}

struct Queue {
    items: Vec<String>,
    seen: usize,
}

impl Queue {
    fn go(&mut self) -> usize {
        let mut v = &self.items[..];
        while v.len() > 1 {
            self.seen += v[0].len();
            v = &v[1..];
        }
        self.items.push(self.seen.to_string());
        self.seen
    }
}

fn pairs(text: &str) {
    let mut rest = text;
    while let Some(end) = rest.find(';') {
        let pair = &rest[..end];
        rest = &rest[end + 1..];
        let eq = pair.find('=').unwrap_or(pair.len());
        print!("{}:{} ", &pair[..eq], &pair[eq..]);
    }
    println!("[{}]", rest);
}

fn main() {
    found_and_dropped();
    one_owner_left();
    let three = Rc::new(3);
    let numbers = vec![Rc::new(1), three.clone(), three];
    println!("{:?} {}", counts(&numbers), Rc::strong_count(&numbers[1]));
    let cells = vec![Cell::new(1), Cell::new(2)];
    bump(&cells);
    println!("{:?}", cells);
    let shared: Vec<Rc<RefCell<i32>>> = (0..3).map(|i| Rc::new(RefCell::new(i))).collect();
    add(&shared);
    println!("{:?}", shared);
    println!("{}", sum(&[Job { id: 7 }, Job { id: 8 }]));
    two_that_follow_each_other();
    let words = ["to", "three", "a", "seven"].map(String::from);
    println!("{}", longest(&words));
    rows_of_a_table();
    let mut q = Queue {
        items: vec!["aa".to_string(), "b".to_string(), "ccc".to_string()],
        seen: 0,
    };
    println!("{} {} {:?}", q.go(), q.go(), q.items);
    pairs("a=1;b;c=22;tail");
}
