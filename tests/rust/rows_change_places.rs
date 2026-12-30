fn steps(n: usize, rounds: usize) -> Vec<u64> {
    let mut a = vec![0u64; n];
    let mut b = vec![0u64; n];
    a[0] = 1;
    let mut from = &mut a;
    let mut to = &mut b;
    for _ in 0..rounds {
        for i in 0..n {
            let left = if i > 0 { from[i - 1] } else { 0 };
            to[i] = from[i] + left;
        }
        (from, to) = (to, from);
    }
    let result = from.clone();
    println!("{:?} {:?}", a, b);
    result
}

fn main() {
    println!("{:?}", steps(5, 3));
    println!("{:?}", steps(4, 4));
}
