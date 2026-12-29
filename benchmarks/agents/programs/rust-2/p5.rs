use std::io::Read;

const BASE: u64 = 1_000_000_000;

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let n: u64 = s.trim().parse().unwrap();
    // little endian limbs of nine digits
    let mut fact: Vec<u64> = vec![1];
    let mut sum: Vec<u64> = vec![0];
    for i in 1..=n {
        let mut carry = 0;
        for limb in fact.iter_mut() {
            let t = *limb * i + carry;
            *limb = t % BASE;
            carry = t / BASE;
        }
        while carry > 0 {
            fact.push(carry % BASE);
            carry /= BASE;
        }
        if sum.len() < fact.len() {
            sum.resize(fact.len(), 0);
        }
        let mut c = 0;
        for j in 0..sum.len() {
            let t = sum[j] + fact.get(j).copied().unwrap_or(0) + c;
            sum[j] = t % BASE;
            c = t / BASE;
        }
        if c > 0 {
            sum.push(c);
        }
    }
    let mut text = sum.last().unwrap().to_string();
    for limb in sum.iter().rev().skip(1) {
        text.push_str(&format!("{:09}", limb));
    }
    let digit_sum: u64 = text.bytes().map(|b| (b - b'0') as u64).sum();
    println!("{} {}", text.len(), digit_sum);
}
