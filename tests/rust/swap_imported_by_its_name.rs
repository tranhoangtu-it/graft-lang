use std::mem::swap;

// `swap` is that of the library here.
fn turns<'a>(mut a: &'a mut Vec<i32>, mut b: &'a mut Vec<i32>, n: usize) {
    for i in 0..n {
        a.push(i as i32);
        swap(&mut a, &mut b);
    }
    match a.len() {
        0 => {}
        _ => swap(&mut a, &mut b),
    }
    a.push(-1);
    swap(a, b);
}

fn main() {
    let (mut x, mut y) = (vec![10], vec![20, 21]);
    turns(&mut x, &mut y, 3);
    println!("{:?} {:?}", x, y);
    let (mut p, mut q) = (1, 2);
    swap(&mut p, &mut q);
    println!("{} {}", p, q);
}
