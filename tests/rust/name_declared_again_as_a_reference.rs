// A name that was a value first and is declared again as a `&mut` in the same block.
#[derive(Clone, Copy, Debug)]
struct P {
    x: i32,
    y: i32,
}

fn in_a_function(mut a: P, b: P) -> i32 {
    let mut cur = a;
    cur.x += 1;
    cur = b;
    cur.y += 4;
    let sum = cur.x + b.y;
    let cur = &mut a;
    cur.x += 1;
    sum + a.x
}

fn greatest_then_moving() {
    let mut v = vec![4, 9, 2];
    let mut at = v[0];
    for i in 1..v.len() {
        if v[i] > at {
            at = v[i];
        }
    }
    println!("{}", at);
    let mut at = &mut v[0];
    *at += 1;
    at = &mut v[2];
    *at += 1;
    println!("{:?}", v);
}

fn arrays() {
    let a = [1, 2, 3];
    let b = [4, 5, 6];
    let mut w = vec![[7, 8, 9], [1, 1, 1]];
    let mut cur = a;
    cur[0] += 1;
    println!("{:?}", cur);
    cur = b;
    cur[0] += 1;
    println!("{:?} {:?} {:?}", cur, a, b);
    let mut cur = &mut w[0];
    cur[1] = 0;
    cur = &mut w[1];
    cur[2] = 0;
    println!("{:?}", w);
}

fn replaced() {
    let v = vec![3, 4];
    let mut w = vec![1];
    let mut z = vec![0, 0];
    let mut x = v[0];
    let old = std::mem::replace(&mut x, 6);
    println!("{} {}", old, x);
    let mut x = &mut w;
    x.push(2);
    x = &mut z;
    x.push(5);
    println!("{:?} {:?}", w, z);
}

fn starred_first() {
    let v = vec![5, 8];
    let mut w = vec![1, 2];
    let x = &v[1];
    let mut x = *x;
    let p = &v[0];
    x += 1;
    println!("{}", x);
    x = *p;
    println!("{}", x);
    let mut x = &mut w[0];
    *x += 3;
    x = &mut w[1];
    *x += 3;
    println!("{:?} {:?}", v, w);
}

fn in_patterns_and_loops() {
    let mut list = vec![P { x: 1, y: 1 }, P { x: 2, y: 2 }];
    let first = list[0];
    let mut p = first;
    p.x += 40;
    p = list[1];
    p.y += 40;
    for p in list.iter_mut() {
        p.x += 1;
        *p = P { x: p.x, y: 0 };
    }
    if let Some(p) = list.last_mut() {
        p.y = 7;
    }
    println!("{:?} {:?} {:?}", p, first, list);
}

fn changed_after_a_block() {
    let mut n = Some(3);
    let mut k = 1;
    if let Some(x) = &mut n {
        let x = x;
        if let Some(x) = Some(9) {
            k += x;
        }
        *x += k;
    }
    println!("{:?} {}", n, k);
}

fn main() {
    let mut a = P { x: 1, y: 2 };
    let b = P { x: 3, y: 4 };
    let mut cur = a;
    cur.x += 10;
    cur = b;
    cur.y += 10;
    println!("{:?}", cur);
    let cur = &mut a;
    cur.x = 0;
    println!("{:?} {:?}", a, b);
    println!("{}", in_a_function(a, b));
    greatest_then_moving();
    arrays();
    replaced();
    starred_first();
    in_patterns_and_loops();
    changed_after_a_block();
}
