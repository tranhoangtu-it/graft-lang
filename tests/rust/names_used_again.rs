// One name for several variables, some of them references: what holds for one of them says
// nothing about the others.
#[derive(Debug, Clone, Copy, PartialEq)]
struct P {
    x: i32,
    y: i32,
}

fn inc(n: &mut i32) {
    *n += 1;
}

fn shift(p: &mut P) {
    p.x += 1;
}

fn copy_after_a_reference() {
    let mut x = 1;
    {
        let a = &mut x;
        *a += 1;
    }
    let mut a = 5;
    a += x;
    let mut m = a;
    inc(&mut m);
    println!("{} {} {}", m, a, x);
}

fn copy_after_a_parameter<'a>(mut c: &'a mut P, d: &'a mut P) {
    c.x += 1;
    c = d;
    c.x += 2;
    let base = P { x: 50, y: 0 };
    let mut c = base;
    c.x += 7;
    println!("{:?} {:?}", c, base);
}

fn copy_of_a_copy() {
    let mut t = 8;
    let v = &mut t;
    *v += 1;
    let v = *v;
    let mut d = v;
    inc(&mut d);
    println!("{} {}", v, d);
}

fn number_of_a_loop() {
    let mut k = 0;
    {
        let i = &mut k;
        *i += 1;
    }
    for i in 0..3 {
        let mut j = i;
        inc(&mut j);
        print!("{}{} ", i, j);
    }
    println!("{}", k);
}

fn shadowed(mut a: &mut i32, b: &mut i32) {
    *a += 1;
    let mut a = *a;
    let c = 100;
    a = c;
    *b = a;
}

fn step_that_is_tried() {
    let mut start = P { x: 0, y: 0 };
    let cur = &mut start;
    cur.y = 3;
    let mut cur = P { x: 10, y: 10 };
    for _ in 1..4 {
        let mut next = cur;
        shift(&mut next);
        if next.y == 12 {
            continue;
        }
        cur.y += 1;
        println!("{:?}", next);
    }
    println!("{:?} {:?}", start, cur);
}

fn array_after_a_reference() {
    fn turn(a: &mut [i32; 3]) {
        a.swap(0, 2);
    }
    let mut z = [0, 0, 1];
    {
        let a = &mut z;
        turn(a);
    }
    let mut a = [1, 2, 3];
    a[1] = 5;
    let mut b = a;
    turn(&mut b);
    println!("{:?} {:?} {:?}", b, a, z);
}

fn in_patterns_and_closures(a: &mut Vec<i32>) -> i32 {
    a.push(1);
    let g = |a: i32| {
        let mut m = a;
        inc(&mut m);
        a * 10 + m
    };
    if let Some(a) = Some(P { x: 5, y: 0 }) {
        let mut m = a;
        shift(&mut m);
        println!("{:?} {:?}", a, m);
    }
    match a.len() {
        a if a > 9 => println!("many"),
        a => {
            let mut m = a as i32;
            inc(&mut m);
            println!("{} {}", a, m);
        }
    }
    g(3)
}

fn replaced_value() {
    let mut t = vec![0];
    {
        let best = &mut t;
        best.push(1);
    }
    let best = 6;
    let mut b = best;
    let old = std::mem::replace(&mut b, 100);
    println!("{} {} {} {:?}", old, b, best, t);
}

struct Link {
    v: i32,
    next: Option<Box<Link>>,
}

impl Link {
    fn last(mut self: &Self) -> i32 {
        while let Some(n) = &self.next {
            self = n;
        }
        self.v
    }
}

fn main() {
    copy_after_a_reference();
    let (mut p, mut q) = (P { x: 0, y: 1 }, P { x: 0, y: 2 });
    copy_after_a_parameter(&mut p, &mut q);
    println!("{:?} {:?}", p, q);
    copy_of_a_copy();
    number_of_a_loop();
    let (mut x, mut y) = (1, 2);
    shadowed(&mut x, &mut y);
    println!("{} {}", x, y);
    step_that_is_tried();
    array_after_a_reference();
    let mut v = vec![];
    println!("{} {:?}", in_patterns_and_closures(&mut v), v);
    replaced_value();
    let n = Link {
        v: 1,
        next: Some(Box::new(Link { v: 2, next: None })),
    };
    println!("{}", n.last());
}
