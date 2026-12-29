use std::io::*;
use std::collections::HashMap;
use std::fmt::Write as W;
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut it = s.split_ascii_whitespace();
    let g: i64 = it.next().unwrap().parse().unwrap();
    let f: i64 = it.next().unwrap().parse().unwrap();
    let h: i64 = it.next().unwrap().parse().unwrap();
    let d: i64 = it.next().unwrap().parse().unwrap();
    let mut inside: HashMap<&str, i64> = HashMap::new();
    let mut out = String::new();
    let mut total = 0i64;
    let mut k = 0;
    while let Some(t) = it.next() {
        k += 1;
        let t: i64 = t.parse().unwrap();
        let op = it.next().unwrap();
        let p = it.next().unwrap();
        if op == "in" {
            if inside.contains_key(p) {
                writeln!(out, "error {}", k).unwrap();
            } else {
                inside.insert(p, t);
            }
        } else if let Some(u) = inside.remove(p) {
            let st = t - u;
            let fee = if st <= g {
                0
            } else {
                let q = st / 1440;
                let r = st - 1440 * q;
                let c = if r == 0 { 0 } else if r <= 60 { f } else { f + h * ((r - 60 + 29) / 30) };
                q * d + c.min(d)
            };
            total += fee;
            writeln!(out, "{} {} {}", p, st, fee).unwrap();
        } else {
            writeln!(out, "error {}", k).unwrap();
        }
    }
    writeln!(out, "total {}\ninside {}", total, inside.len()).unwrap();
    let mut v: Vec<_> = inside.into_iter().collect();
    v.sort();
    for (p, u) in v {
        writeln!(out, "{} {}", p, u).unwrap();
    }
    print!("{}", out);
}
