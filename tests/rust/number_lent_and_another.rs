fn bump<'a>(mut m: &'a mut i32, other: &'a mut i32) {
    *m += 1;
    m = other;
    *m += 100;
}

fn smaller<'a>(mut a: &'a i32, b: &'a i32) -> i32 {
    if *b < *a {
        a = b;
    }
    *a
}

fn main() {
    let mut x = 1;
    let mut y = 2;
    bump(&mut x, &mut y);
    println!("{} {}", x, y);
    println!("{} {} {}", smaller(&x, &y), x, y);
    println!("{} {} {}", smaller(&y, &x), x, y);
    let mut m = &mut x;
    *m += 10;
    m = &mut y;
    *m += 20;
    println!("{} {}", x, y);
    let mut total = 0;
    let mut count = 0;
    let mut target = &mut total;
    for i in 1..=4 {
        *target += i;
        if i == 2 {
            target = &mut count;
        }
    }
    println!("{} {}", total, count);
}
