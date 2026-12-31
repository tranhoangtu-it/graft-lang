use std::ops::{Deref, DerefMut};
struct Name {
    first: String,
    len: usize,
}
impl Deref for Name {
    type Target = String;
    fn deref(&self) -> &String {
        &self.first
    }
}
struct Pair {
    a: Vec<i32>,
    b: Vec<i32>,
}
impl Deref for Pair {
    type Target = Vec<i32>;
    fn deref(&self) -> &Vec<i32> {
        &self.a
    }
}
impl DerefMut for Pair {
    fn deref_mut(&mut self) -> &mut Vec<i32> {
        &mut self.a
    }
}
impl Pair {
    fn push(&mut self, x: i32) {
        self.b.push(x);
    }
    fn total(&self) -> i32 {
        self.iter().sum::<i32>() + self.b.iter().sum::<i32>()
    }
}
fn first_char(s: &String) -> char {
    s.chars().next().unwrap()
}
fn main() {
    let n = Name {
        first: "Ann".to_string(),
        len: 99,
    };
    println!("{} {}", n.len, n.len());
    println!("{} {}", n.to_string(), n.as_str());
    let s = n.as_str();
    println!("{s} {}", s.len());
    let t = n.to_uppercase();
    println!("{t} {}", first_char(&n));
    let c = n.clone();
    println!("{c}");
    let mut p = Pair {
        a: vec![1, 2],
        b: vec![],
    };
    p.push(5);
    p.extend([7, 8]);
    println!("{} {} {:?} {:?}", p.len(), p.total(), p.b, p.a);
    p.retain(|x| x % 2 == 1);
    p.insert(0, 4);
    if let Some(x) = p.last_mut() {
        *x *= 10;
    }
    if let Some(x) = p.get(1) {
        println!("{x}");
    }
    println!("{:?} {:?}", *p, p.iter().position(|&x| x == 70));
    for x in p.iter_mut() {
        *x += 1;
    }
    let taken: Vec<i32> = p.drain(..).collect();
    println!("{:?} {}", taken, p.is_empty());
    let q = &p;
    println!("{} {}", q.len(), q.b.len());
    let all = vec![
        Name {
            first: "x".into(),
            len: 1,
        },
        Name {
            first: "yy".into(),
            len: 2,
        },
    ];
    println!(
        "{}",
        all.iter().map(|n| n.len() * 10 + n.len).sum::<usize>()
    );
    println!(
        "{:?}",
        all.iter().map(|n| n.to_uppercase()).collect::<Vec<_>>()
    );
    println!("{}", all.iter().any(|n| n.starts_with('y')));
}
