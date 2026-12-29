fn f(v: &[i32]) -> Option<i32> {
    let m = v.iter().max();
    m.copied()
}
fn g(v: &[i32]) -> Option<&i32> {
    v.iter().min()
}
fn main() {
    let a = vec![3, 1, 2];
    let b = vec![5, 4];
    println!("{}", a.iter().max() < b.iter().max());
    println!("{}", a.iter().max() == Some(&3));
    let m = a.iter().max();
    if m > Some(&2) {
        println!("big");
    }
    println!("{:?} {:?}", f(&a), g(&b));
    let mut bests = Vec::new();
    bests.push(a.iter().max());
    println!("{:?}", bests);
    let n = a.iter().map(|x| x * 2).min();
    println!("{:?} {}", n, n.unwrap() + 1);
    let e: Vec<i32> = Vec::new();
    let z = e.iter().max();
    println!("{}", z.is_none());
    let big = match a.iter().max() {
        Some(x) if *x > 2 => "yes",
        Some(_) => "no",
        None => "none",
    };
    println!("{big}");
}
