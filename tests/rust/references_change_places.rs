fn ordered<'a>(mut a: &'a String, mut b: &'a String) -> String {
    if a > b {
        std::mem::swap(&mut a, &mut b);
    }
    format!("{}<={}", a, b)
}

fn main() {
    let a = String::from("pear");
    let b = String::from("apple");
    let (mut p, mut q) = (&a, &b);
    std::mem::swap(&mut p, &mut q);
    println!("{} {} {} {}", a, b, p, q);
    println!("{} {} {}", ordered(&a, &b), a, b);

    let x = vec![1, 2, 3];
    let y = vec![9];
    let mut big = &x;
    let mut small = &y;
    if big.len() < small.len() {
        std::mem::swap(&mut big, &mut small);
    }
    std::mem::swap(&mut big, &mut small);
    println!("{:?} {:?} {:?} {:?}", big, small, x, y);

    let m = 5;
    let n = 7;
    let mut lo = &m;
    let mut hi = &n;
    if *lo < *hi {
        let t = lo;
        lo = hi;
        hi = t;
    }
    println!("{} {} {} {}", lo, hi, m, n);
}
