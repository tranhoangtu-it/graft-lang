// A function of the program that is called `swap` is that one, and one that is imported is
// the one of the library: for two variables that are a `&mut` that exchanges what they lead to.
use std::mem;

fn swap(x: &mut i32, y: &mut i32) {
    let t = *x;
    *x = *y;
    *y = t + 100;
}

struct Pile;

impl Pile {
    fn swap(x: &mut Vec<i32>, y: &mut Vec<i32>) {
        mem::swap(x, y);
        x.push(0);
    }

    fn order(mut a: &mut Vec<i32>, mut b: &mut Vec<i32>) {
        if a.len() > b.len() {
            Self::swap(&mut a, &mut b);
        }
        Pile::swap(&mut a, &mut b);
    }
}

fn order(mut a: &mut i32, mut b: &mut i32) {
    if *a > *b {
        swap(&mut a, &mut b);
    }
}

fn turns<'a>(mut a: &'a mut Vec<i32>, mut b: &'a mut Vec<i32>) {
    mem::swap(&mut a, &mut b);
    a.push(1);
    std::mem::swap(&mut a, &mut b);
    a.push(2);
    mem::swap(a, b);
    a.push(3);
}

fn main() {
    let (mut x, mut y) = (2, 1);
    order(&mut x, &mut y);
    println!("{} {}", x, y);
    let (mut v, mut w) = (vec![1, 2, 3], vec![4]);
    Pile::order(&mut v, &mut w);
    println!("{:?} {:?}", v, w);
    turns(&mut v, &mut w);
    println!("{:?} {:?}", v, w);
}
