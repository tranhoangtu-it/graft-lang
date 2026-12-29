use std::io::Read;

type Matrix = Vec<Vec<u64>>;

fn mul(a: &Matrix, b: &Matrix, m: u64) -> Matrix {
    let k = a.len();
    let mut r = vec![vec![0u64; k]; k];
    for i in 0..k {
        for l in 0..k {
            for j in 0..k {
                r[i][j] = (r[i][j] + a[i][l] * b[l][j] % m) % m;
            }
        }
    }
    r
}

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let v: Vec<i64> = s.split_whitespace().map(|x| x.parse().unwrap()).collect();
    let k = v[0] as usize;
    let mut n = v[1] as u64;
    let m = v[2];
    let c: Vec<u64> = v[3..3 + k].iter().map(|x| x.rem_euclid(m) as u64).collect();
    let a: Vec<u64> = v[3 + k..3 + 2 * k].iter().map(|x| x.rem_euclid(m) as u64).collect();
    let m = m as u64;
    if n < k as u64 {
        println!("{}", a[n as usize]);
        return;
    }
    // state is (a(i), a(i+1), ..., a(i+k-1))
    let mut base = vec![vec![0u64; k]; k];
    for i in 0..k - 1 {
        base[i][i + 1] = 1 % m;
    }
    for j in 0..k {
        base[k - 1][j] = c[k - 1 - j];
    }
    let mut result = vec![vec![0u64; k]; k];
    for i in 0..k {
        result[i][i] = 1 % m;
    }
    while n > 0 {
        if n & 1 == 1 {
            result = mul(&result, &base, m);
        }
        base = mul(&base, &base, m);
        n >>= 1;
    }
    let mut out = 0u64;
    for j in 0..k {
        out = (out + result[0][j] * a[j] % m) % m;
    }
    println!("{}", out);
}
