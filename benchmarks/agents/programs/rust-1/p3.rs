use std::io::*;

type Matrix = Vec<Vec<u64>>;

fn mul(a: &Matrix, b: &Matrix, m: u64) -> Matrix {
    let k = a.len();
    let mut r = vec![vec![0u64; k]; k];
    for i in 0..k {
        for l in 0..k {
            for j in 0..k {
                r[i][j] = (r[i][j] + a[i][l] * b[l][j]) % m;
            }
        }
    }
    r
}

fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let v: Vec<i64> = s.split_whitespace().map(|x| x.parse().unwrap()).collect();
    let k = v[0] as usize;
    let mut n = v[1] as u64;
    let m = v[2];
    let c = &v[3..3 + k];
    let a = &v[3 + k..3 + 2 * k];
    let mu = m as u64;
    let mut base = vec![vec![0u64; k]; k];
    for j in 0..k {
        base[0][j] = c[j].rem_euclid(m) as u64;
    }
    for i in 1..k {
        base[i][i - 1] = 1 % mu;
    }
    let mut p = vec![vec![0u64; k]; k];
    for i in 0..k {
        p[i][i] = 1 % mu;
    }
    while n > 0 {
        if n & 1 == 1 {
            p = mul(&p, &base, mu);
        }
        base = mul(&base, &base, mu);
        n >>= 1;
    }
    // state is (a(t+k-1), .., a(t)); a(n) is the last entry of P^n times the initial state
    let mut res = 0u64;
    for j in 0..k {
        res = (res + p[k - 1][j] * (a[k - 1 - j].rem_euclid(m) as u64)) % mu;
    }
    println!("{}", res);
}
