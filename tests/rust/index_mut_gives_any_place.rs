use std::ops::{Index, IndexMut};

struct Pair {
    a: i32,
    b: i32,
}
impl Pair {
    fn slot(&mut self, i: usize) -> &mut i32 {
        match i {
            0 => &mut self.a,
            _ => &mut self.b,
        }
    }
}
impl Index<usize> for Pair {
    type Output = i32;
    fn index(&self, i: usize) -> &i32 {
        if i == 0 {
            &self.a
        } else {
            &self.b
        }
    }
}
impl IndexMut<usize> for Pair {
    fn index_mut(&mut self, i: usize) -> &mut i32 {
        self.slot(i)
    }
}

struct Inner {
    v: Vec<i32>,
    p: Pair,
}
struct Outer {
    inner: Inner,
    k: i32,
}
impl Index<usize> for Outer {
    type Output = i32;
    fn index(&self, i: usize) -> &i32 {
        if i < 10 {
            &self.inner.v[i]
        } else if i == 10 {
            &self.inner.p.a
        } else {
            &self.k
        }
    }
}
impl IndexMut<usize> for Outer {
    fn index_mut(&mut self, i: usize) -> &mut i32 {
        if i < 10 {
            &mut self.inner.v[i]
        } else if i == 10 {
            &mut self.inner.p.a
        } else {
            &mut self.k
        }
    }
}

fn main() {
    let mut p = Pair { a: 1, b: 2 };
    p[0] = 10;
    p[1] += 5;
    p[1] *= 2;
    println!("{} {} {}", p.a, p.b, p[0] + p[1]);
    let mut o = Outer {
        inner: Inner {
            v: vec![1, 2, 3],
            p: Pair { a: 7, b: 8 },
        },
        k: 100,
    };
    o[0] = 9;
    o[2] -= 1;
    o[10] += 1;
    o[11] = o[0] + o[10];
    println!("{:?} {} {} {}", o.inner.v, o.inner.p.a, o.inner.p.b, o.k);
    std::mem::swap(&mut o[0], &mut p[0]);
    println!("{} {}", o[0], p[0]);
    let old = std::mem::replace(&mut p[1], 77);
    println!("{} {}", old, p[1]);
    let t = std::mem::take(&mut o[11]);
    println!("{} {}", t, o.k);
    let r = &mut p[0];
    *r += 1;
    *r *= 3;
    println!("{}", p.a);
    for i in 0..2 {
        p[i] = (i as i32) * 4;
    }
    println!("{} {}", p.a, p.b);
}
