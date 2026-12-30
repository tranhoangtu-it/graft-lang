use std::ops::{Index, IndexMut};
#[derive(Clone, Copy)]
struct Row(usize);
#[derive(Clone, Copy)]
struct Col(usize);
#[derive(Clone, Copy, PartialEq)]
enum Name {
    First,
    Last,
}
#[derive(Debug)]
struct T {
    v: Vec<i32>,
    w: Vec<i32>,
}
impl Index<usize> for T {
    type Output = i32;
    fn index(&self, i: usize) -> &i32 {
        &self.v[i]
    }
}
impl IndexMut<usize> for T {
    fn index_mut(&mut self, i: usize) -> &mut i32 {
        &mut self.v[i]
    }
}
impl Index<Name> for T {
    type Output = i32;
    fn index(&self, n: Name) -> &i32 {
        match n {
            Name::First => &self.w[0],
            Name::Last => &self.w[self.w.len() - 1],
        }
    }
}
impl IndexMut<Name> for T {
    fn index_mut(&mut self, n: Name) -> &mut i32 {
        match n {
            Name::First => &mut self.w[0],
            Name::Last => self.w.last_mut().unwrap(),
        }
    }
}
impl Index<Row> for T {
    type Output = i32;
    fn index(&self, r: Row) -> &i32 {
        &self.w[r.0]
    }
}
impl IndexMut<Row> for T {
    fn index_mut(&mut self, r: Row) -> &mut i32 {
        &mut self.w[r.0]
    }
}
impl Index<&str> for T {
    type Output = Vec<i32>;
    fn index(&self, s: &str) -> &Vec<i32> {
        if s == "v" {
            &self.v
        } else {
            &self.w
        }
    }
}
impl T {
    fn index_of(&self, x: i32) -> Option<usize> {
        self.v.iter().position(|y| *y == x)
    }
}
fn main() {
    let mut t = T {
        v: vec![1, 2, 3],
        w: vec![7, 8, 9],
    };
    println!("{} {} {} {:?}", t[0], t[Name::Last], t[Row(1)], t["w"]);
    t[Name::First] = 70;
    t[Name::Last] += 1;
    t[Row(1)] *= 2;
    t[2] = 30;
    println!("{:?} {} {}", t, t[Name::First] + t[2], t["v"].len());
    println!("{:?} {:?}", t.index_of(30), t.index_of(31));
    let _ = Col(1).0;
}
