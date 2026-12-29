use std::io::Read;

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let n: u32 = s.trim().parse().unwrap();
    let (mut count, mut best, mut best_start, mut run) = (0u32, 0u32, 0u32, 0u32);
    for i in 1..=n {
        let mut t = i;
        let mut sum = 0;
        while t > 0 {
            sum += t % 10;
            t /= 10;
        }
        if i % sum == 0 {
            count += 1;
            run += 1;
            if run > best {
                best = run;
                best_start = i - run + 1;
            }
        } else {
            run = 0;
        }
    }
    println!("{} {} {}", count, best, best_start);
}
