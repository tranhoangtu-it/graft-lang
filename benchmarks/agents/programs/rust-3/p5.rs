use std::io::*;

const BASE: u64 = 1_000_000_000;

fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let n: u64 = s.trim().parse().unwrap();
    // little-endian limbs of nine digits
    let mut factorial: Vec<u64> = vec![1];
    let mut sum: Vec<u64> = vec![0];
    for i in 1..=n {
        let mut carry = 0;
        for limb in factorial.iter_mut() {
            let t = *limb * i + carry;
            *limb = t % BASE;
            carry = t / BASE;
        }
        while carry > 0 {
            factorial.push(carry % BASE);
            carry /= BASE;
        }
        if sum.len() < factorial.len() {
            sum.resize(factorial.len(), 0);
        }
        let mut carry = 0;
        for j in 0..sum.len() {
            let t = sum[j] + factorial.get(j).copied().unwrap_or(0) + carry;
            sum[j] = t % BASE;
            carry = t / BASE;
        }
        if carry > 0 {
            sum.push(carry);
        }
    }
    let mut text = sum.last().unwrap().to_string();
    for limb in sum.iter().rev().skip(1) {
        text.push_str(&format!("{:09}", limb));
    }
    let digit_sum: u64 = text.bytes().map(|b| (b - b'0') as u64).sum();
    println!("{} {}", text.len(), digit_sum);
}
