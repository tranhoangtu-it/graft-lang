fn sieve(limit: usize) -> Vec<usize> {
    let mut composite = vec![false; limit + 1];
    let mut primes = Vec::new();
    for n in 2..=limit {
        if composite[n] {
            continue;
        }
        primes.push(n);
        for multiple in (n * n..=limit).step_by(n) {
            composite[multiple] = true;
        }
    }
    primes
}

fn factorize(mut n: u64) -> Vec<(u64, u32)> {
    let mut factors = Vec::new();
    let mut d = 2;
    while d * d <= n {
        let mut exp = 0;
        while n % d == 0 {
            n /= d;
            exp += 1;
        }
        if exp > 0 {
            factors.push((d, exp));
        }
        d += if d == 2 { 1 } else { 2 };
    }
    if n > 1 {
        factors.push((n, 1));
    }
    factors
}

fn extended_gcd(a: i64, b: i64) -> (i64, i64, i64) {
    if b == 0 {
        (a, 1, 0)
    } else {
        let (g, x, y) = extended_gcd(b, a % b);
        (g, y, x - (a / b) * y)
    }
}

fn mod_inverse(a: i64, m: i64) -> Option<i64> {
    match extended_gcd(a, m) {
        (1, x, _) => Some(x.rem_euclid(m)),
        _ => None,
    }
}

/// Chinese remainder theorem for pairwise coprime moduli.
fn crt(congruences: &[(i64, i64)]) -> Option<i64> {
    let product: i64 = congruences.iter().map(|&(_, m)| m).product();
    congruences.iter().try_fold(0, |acc, &(r, m)| {
        let partial = product / m;
        let inv = mod_inverse(partial, m)?;
        Some((acc + r * partial % product * inv) % product)
    })
}

fn main() {
    let primes = sieve(10_000);
    println!("primes below 10000: {}", primes.len());
    println!("last five: {:?}", &primes[primes.len() - 5..]);
    let twins = primes.windows(2).filter(|w| w[1] - w[0] == 2).count();
    println!("twin pairs: {twins}");

    for n in [360u64, 9_699_690, 1_000_000_007, 1 << 20] {
        let factors = factorize(n);
        let divisors: u32 = factors.iter().map(|&(_, e)| e + 1).product();
        let text: Vec<String> = factors
            .iter()
            .map(|&(p, e)| if e > 1 { format!("{p}^{e}") } else { p.to_string() })
            .collect();
        println!("{n} = {} ({divisors} divisors)", text.join(" * "));
    }

    println!("inverse of 3 mod 11: {:?}", mod_inverse(3, 11));
    println!("inverse of 6 mod 9: {:?}", mod_inverse(6, 9));
    if let Some(x) = crt(&[(2, 3), (3, 5), (2, 7)]) {
        println!("crt solution: {x}");
    }
}
