#[derive(Debug, Clone, Copy)]
struct P {
    x: i32,
    y: i32,
}

fn pick<'a>(a: &'a mut P, b: &'a mut P, second: bool) {
    let mut p = a;
    if second {
        p = b;
    }
    p.x += 1;
    p.y = p.x * 2;
}

fn count(a: &mut i32, b: &mut i32) {
    let mut c = a;
    *c += 1;
    c = b;
    *c += 5;
}

fn copy(a: &mut i32) -> i32 {
    let mut c = *a;
    c += 1;
    c
}

fn main() {
    let mut a = P { x: 1, y: 1 };
    let mut b = P { x: 10, y: 10 };
    pick(&mut a, &mut b, false);
    pick(&mut a, &mut b, true);
    println!("{:?} {:?}", a, b);
    let (mut m, mut n) = (1, 2);
    count(&mut m, &mut n);
    println!("{} {} {}", copy(&mut m), m, n);
}
