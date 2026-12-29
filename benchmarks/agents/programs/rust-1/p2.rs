use std::io::*;

fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let v: Vec<i64> = s.split_whitespace().map(|x| x.parse().unwrap()).collect();
    let (n, a, b, c, d) = (v[0] as usize, v[1], v[2], v[3], v[4]);
    // all fractions per denominator, then remove the ones that reduce to a smaller denominator
    let mut g = vec![0i64; n + 1];
    for y in 1..=n {
        let t = y as i64;
        g[y] = (c * t - 1) / d - (a * t) / b;
    }
    let mut total = 0i64;
    for y in 1..=n {
        total += g[y];
        let own = g[y];
        let mut m = 2 * y;
        while m <= n {
            g[m] -= own;
            m += y;
        }
    }
    println!("{}", total);
}
