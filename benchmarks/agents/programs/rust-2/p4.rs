use std::io::Read;

fn mulmod(a: u64, b: u64, m: u64) -> u64 {
    (a as u128 * b as u128 % m as u128) as u64
}

fn powmod(mut a: u64, mut e: u64, m: u64) -> u64 {
    let mut r = 1;
    while e > 0 {
        if e & 1 == 1 {
            r = mulmod(r, a, m);
        }
        a = mulmod(a, a, m);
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
    'outer: for &a in BASES.iter() {
        let mut x = powmod(a, d, n);
        if x == 1 || x == n - 1 {
            continue;
        }
        for _ in 1..s {
            x = mulmod(x, x, n);
            if x == n - 1 {
                continue 'outer;
            }
        }
        return false;
    }
    true
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

// n is odd and composite
fn find_factor(n: u64) -> u64 {
    let mut c = 1u64;
    loop {
        let f = |x: u64| (mulmod(x, x, n) + c) % n;
        let mut x = 2u64;
        let mut y = 2u64;
        let mut g = 1u64;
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
    let d = find_factor(n);
    factor(d, out);
    factor(n / d, out);
}

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    for word in s.split_whitespace() {
        let n: u64 = word.parse().unwrap();
        let mut m = n;
        let mut primes = Vec::new();
        for &p in BASES.iter() {
            while m % p == 0 {
                primes.push(p);
                m /= p;
            }
        }
        factor(m, &mut primes);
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
