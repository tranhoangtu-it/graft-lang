use std::io::*;

fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let n: u64 = s.trim().parse().unwrap();
    let (mut count, mut run, mut best, mut first) = (0u64, 0u64, 0u64, 0u64);
    for i in 1..=n {
        let mut x = i;
        let mut d = 0;
        while x > 0 {
            d += x % 10;
            x /= 10;
        }
        if i % d == 0 {
            count += 1;
            run += 1;
            if run > best {
                best = run;
                first = i - run + 1;
            }
        } else {
            run = 0;
        }
    }
    println!("{} {} {}", count, best, first);
}
