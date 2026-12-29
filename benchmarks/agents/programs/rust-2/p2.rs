use std::io::Read;

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let v: Vec<i64> = s.split_whitespace().map(|x| x.parse().unwrap()).collect();
    let (n, a, b, c, d) = (v[0] as usize, v[1], v[2], v[3], v[4]);
    // count[y] starts as all numerators strictly inside, then drops the reducible ones
    let mut count = vec![0i64; n + 1];
    for y in 1..=n {
        let t = y as i64;
        count[y] = (c * t - 1) / d - (a * t) / b;
    }
    let mut total = 0i64;
    for y in 1..=n {
        let own = count[y];
        total += own;
        let mut m = 2 * y;
        while m <= n {
            count[m] -= own;
            m += y;
        }
    }
    println!("{}", total);
}
