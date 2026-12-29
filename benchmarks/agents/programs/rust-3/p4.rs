use std::io::*;

fn mul(a: u64, b: u64, m: u64) -> u64 {
    ((a as u128 * b as u128) % m as u128) as u64
}

fn power(mut a: u64, mut e: u64, m: u64) -> u64 {
    let mut r = 1;
    while e > 0 {
        if e & 1 == 1 {
            r = mul(r, a, m);
        }
        a = mul(a, a, m);
        e >>= 1;
    }
    r
}

fn is_prime(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    for p in [2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37] {
        if n % p == 0 {
            return n == p;
        }
    }
    let s = (n - 1).trailing_zeros();
    let d = (n - 1) >> s;
    'bases: for a in [2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37] {
        let mut x = power(a, d, n);
        if x == 1 || x == n - 1 {
            continue;
        }
        for _ in 1..s {
            x = mul(x, x, n);
            if x == n - 1 {
                continue 'bases;
            }
        }
        return false;
    }
    true
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

// n is composite and has no factor below 40
fn find_factor(n: u64) -> u64 {
    let mut c = 1;
    loop {
        let step = |x: u64| (mul(x, x, n) + c) % n;
        let (mut x, mut y, mut d) = (2u64, 2u64, 1u64);
        while d == 1 {
            x = step(x);
            y = step(step(y));
            d = gcd(x.abs_diff(y), n);
        }
        if d != n {
            return d;
        }
        c += 1;
    }
}

fn split(n: u64, out: &mut Vec<u64>) {
    if n == 1 {
        return;
    }
    if is_prime(n) {
        out.push(n);
        return;
    }
    let d = find_factor(n);
    split(d, out);
    split(n / d, out);
}

fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    for word in s.split_whitespace() {
        let n: u64 = word.parse().unwrap();
        let mut rest = n;
        let mut primes = Vec::new();
        for p in 2..1000u64 {
            while rest % p == 0 {
                primes.push(p);
                rest /= p;
            }
        }
        split(rest, &mut primes);
        primes.sort();
        let mut parts = Vec::new();
        let mut i = 0;
        while i < primes.len() {
            let mut j = i;
            while j < primes.len() && primes[j] == primes[i] {
                j += 1;
            }
            if j - i > 1 {
                parts.push(format!("{}^{}", primes[i], j - i));
            } else {
                parts.push(primes[i].to_string());
            }
            i = j;
        }
        println!("{} = {}", n, parts.join(" * "));
    }
}
