fn main() {
    let v = vec![1, 2, 3];
    let mut c = v.iter().cycle();
    println!(
        "{:?} {:?} {:?} {:?}",
        c.next(),
        c.next(),
        c.next(),
        c.next()
    );
    let mut odd = (1..).filter(|x| x % 2 == 1);
    println!("{:?} {:?}", odd.next(), odd.next());
    let mut sq = (0..).map(|x| x * x);
    let first: Vec<i32> = sq.by_ref().take(3).collect();
    println!("{:?} {:?}", first, sq.next());
    let mut ids = 100..;
    println!("{:?} {:?}", ids.next(), ids.next());
    let mut turn = ["a", "b"].iter().cycle();
    for i in 0..5 {
        print!("{}{} ", i, turn.next().unwrap());
    }
    println!();
    let mut fib =
        std::iter::successors(Some((0u64, 1u64)), |&(a, b)| Some((b, a + b))).map(|p| p.0);
    println!("{:?} {:?} {:?}", fib.next(), fib.next(), fib.next());
}
