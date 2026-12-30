fn show<'a>(mut a: &'a str, mut b: &'a str) -> String {
    if a.len() > b.len() {
        (a, b) = (b, a);
    }
    format!("{}<{}", a, b)
}

fn main() {
    let x = String::from("longer");
    let y = String::from("abc");
    println!("{} {}", show(&x, &y), show(&y, &x));
    let v = vec![3, 1];
    let w = vec![2];
    let mut p = &v;
    let mut q = &w;
    if p.len() > q.len() {
        (p, q) = (q, p);
    }
    println!("{:?} {:?} {:?} {:?}", p, q, v, w);
    let mut m = &v;
    m = &w;
    let mut n = &v;
    std::mem::swap(&mut m, &mut n);
    println!("{:?} {:?} {:?} {:?}", m, n, v, w);
    println!("{} {}", x, y);
}
