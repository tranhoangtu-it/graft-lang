use std::io::*;

type Matrix = Vec<Vec<u64>>;

fn multiply(x: &Matrix, y: &Matrix, m: u64) -> Matrix {
    let k = x.len();
    let mut r = vec![vec![0u64; k]; k];
    for i in 0..k {
        for l in 0..k {
            for j in 0..k {
                r[i][j] = (r[i][j] + x[i][l] * y[l][j]) % m;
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
    let c: Vec<u64> = v[3..3 + k].iter().map(|x| x.rem_euclid(m) as u64).collect();
    let a: Vec<u64> = v[3 + k..3 + 2 * k].iter().map(|x| x.rem_euclid(m) as u64).collect();
    let m = m as u64;
    let mut base = vec![vec![0u64; k]; k];
    base[0] = c;
    for i in 1..k {
        base[i][i - 1] = 1 % m;
    }
    // state is (a(k-1), .., a(0)); after n steps its last entry is a(n)
    let mut power = vec![vec![0u64; k]; k];
    for i in 0..k {
        power[i][i] = 1 % m;
    }
    while n > 0 {
        if n & 1 == 1 {
            power = multiply(&power, &base, m);
        }
        base = multiply(&base, &base, m);
        n >>= 1;
    }
    let mut result = 0u64;
    for j in 0..k {
        result = (result + power[k - 1][j] * a[k - 1 - j]) % m;
    }
    println!("{}", result);
}
