use std::io::*;

fn mulm(a: u64, b: u64, m: u64) -> u64 {
    ((a as u128 * b as u128) % m as u128) as u64
}

fn powm(mut a: u64, mut e: u64, m: u64) -> u64 {
    let mut r = 1;
    while e > 0 {
        if e & 1 == 1 {
            r = mulm(r, a, m);
        }
        a = mulm(a, a, m);
        e >>= 1;
    }
    r
}

const BASES: [u64; 12] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];

fn is_prime(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    for &p in BASES.iter() {
        if n % p == 0 {
            return n == p;
        }
    }
    let s = (n - 1).trailing_zeros();
    let d = (n - 1) >> s;
    'bases: for &a in BASES.iter() {
        let mut x = powm(a, d, n);
        if x == 1 || x == n - 1 {
            continue;
        }
        for _ in 1..s {
            x = mulm(x, x, n);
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

// n is odd and composite
fn divisor(n: u64) -> u64 {
    let mut c = 1;
    loop {
        let f = |x: u64| (mulm(x, x, n) + c) % n;
        let (mut x, mut y, mut g) = (2u64, 2u64, 1u64);
        while g == 1 {
            x = f(x);
            y = f(f(y));
            g = gcd(x.abs_diff(y), n);
        }
        if g != n {
            return g;
        }
        c += 1;
    }
}

fn factor(n: u64, out: &mut Vec<u64>) {
    if n == 1 {
        return;
    }
    if is_prime(n) {
        out.push(n);
        return;
    }
    let d = divisor(n);
    factor(d, out);
    factor(n / d, out);
}

fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    for w in s.split_whitespace() {
        let n: u64 = w.parse().unwrap();
        let mut m = n;
        let mut f = Vec::new();
        while m % 2 == 0 {
            f.push(2);
            m /= 2;
        }
        factor(m, &mut f);
        f.sort();
        let mut parts = Vec::new();
        let mut i = 0;
        while i < f.len() {
            let mut j = i;
            while j < f.len() && f[j] == f[i] {
                j += 1;
            }
            if j - i > 1 {
                parts.push(format!("{}^{}", f[i], j - i));
            } else {
                parts.push(format!("{}", f[i]));
            }
            i = j;
        }
        println!("{} = {}", n, parts.join(" * "));
    }
}
