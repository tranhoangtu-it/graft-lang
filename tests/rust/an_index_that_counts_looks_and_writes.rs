use std::collections::BTreeSet;
use std::ops::{Index, IndexMut};

struct Shelf {
    rows: Vec<Vec<i32>>,
    sets: Vec<BTreeSet<i32>>,
    looks: std::cell::Cell<u32>,
    writes: u32,
}
impl Index<usize> for Shelf {
    type Output = Vec<i32>;
    fn index(&self, i: usize) -> &Vec<i32> {
        self.looks.set(self.looks.get() + 1);
        &self.rows[i]
    }
}
impl IndexMut<usize> for Shelf {
    fn index_mut(&mut self, i: usize) -> &mut Vec<i32> {
        self.writes += 1;
        while self.rows.len() <= i {
            self.rows.push(Vec::new());
        }
        &mut self.rows[i]
    }
}
impl Index<char> for Shelf {
    type Output = BTreeSet<i32>;
    fn index(&self, c: char) -> &BTreeSet<i32> {
        &self.sets[(c as u8 - b'a') as usize]
    }
}
impl IndexMut<char> for Shelf {
    fn index_mut(&mut self, c: char) -> &mut BTreeSet<i32> {
        self.writes += 100;
        &mut self.sets[(c as u8 - b'a') as usize]
    }
}

fn look(s: &Shelf, n: usize) -> i32 {
    let a: i32 = s[0].iter().take(2).sum();
    let b: i32 = s[0].iter().take(n).sum();
    let c =
        s[0].first().copied().unwrap_or(0) + s[0].get(1).copied().unwrap_or(0) + s[0].len() as i32;
    let d = s['a'].iter().take(n).count() as i32
        + s['a'].get(&4).copied().unwrap_or(0)
        + s['a'].iter().take(1).sum::<i32>();
    let e = s[0].iter().map(|x| x * 2).max().unwrap_or(0)
        + s[0].iter().rev().skip(1).next().copied().unwrap_or(0);
    let f = if s[0].contains(&3) { 1000 } else { 0 }
        + s[0][1]
        + s[0].iter().position(|x| *x == 3).map_or(0, |i| i as i32);
    a + b + c + d + e + f
}

fn main() {
    let mut s = Shelf {
        rows: vec![vec![1, 2, 3]],
        sets: vec![BTreeSet::from([4, 5])],
        looks: std::cell::Cell::new(0),
        writes: 0,
    };
    println!("{} {} {}", look(&s, 2), s.looks.get(), s.writes);
    s[2].push(7);
    println!("{:?} {}", s.rows, s.writes);
    println!("{:?} {}", s['a'].take(&4), s.writes);
    println!("{:?} {}", s['a'].get(&5), s.writes);
    println!("{:?} {}", s[2].iter().take(1).collect::<Vec<_>>(), s.writes);
    println!("{:?} {}", s[2].last(), s.writes);
    s[2].sort();
    s[2][0] += 1;
    let r = &s[2];
    println!("{:?}", r);
    println!("{} {}", s.looks.get(), s.writes);
    for x in s[0].iter() {
        print!("{} ", x);
    }
    for x in &s[0] {
        print!("{} ", x);
    }
    for x in s[0].iter_mut() {
        *x += 1;
    }
    println!("{:?} {} {}", s.rows, s.looks.get(), s.writes);
    match s[2].get_mut(0) {
        Some(8) => println!("eight"),
        Some(x) => println!("{}", x),
        None => println!("none"),
    }
    if let Some(x) = s[2].iter().next() {
        println!("{}", x);
    }
    if s[0].is_empty() || s[2].len() > 5 {
        println!("no");
    }
    println!("{} {}", s.looks.get(), s.writes);
}
