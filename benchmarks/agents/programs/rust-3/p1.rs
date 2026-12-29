use std::io::*;

fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let n: usize = s.trim().parse().unwrap();
    let mut digits = vec![0u32; n + 1];
    let (mut count, mut run, mut best, mut start) = (0usize, 0usize, 0usize, 0usize);
    for i in 1..=n {
        digits[i] = digits[i / 10] + (i % 10) as u32;
        if i % digits[i] as usize == 0 {
            count += 1;
            run += 1;
            if run > best {
                best = run;
                start = i + 1 - run;
            }
        } else {
            run = 0;
        }
    }
    println!("{} {} {}", count, best, start);
}
