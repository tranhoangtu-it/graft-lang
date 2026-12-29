use std::collections::BTreeMap;
use std::fmt::Write;
use std::io::Read;

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let mut lines = s.lines();
    let h: Vec<i64> = lines.next().unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let (g, f, hh, d) = (h[0], h[1], h[2], h[3]);
    let mut inside: BTreeMap<&str, i64> = BTreeMap::new();
    let mut out = String::new();
    let mut total = 0i64;
    for (i, line) in lines.enumerate() {
        let mut it = line.split_whitespace();
        let t: i64 = it.next().unwrap().parse().unwrap();
        let op = it.next().unwrap();
        let p = it.next().unwrap();
        if op == "in" {
            if inside.contains_key(p) {
                writeln!(out, "error {}", i + 1).unwrap();
            } else {
                inside.insert(p, t);
            }
        } else if let Some(u) = inside.remove(p) {
            let st = t - u;
            let fee = if st <= g {
                0
            } else {
                let q = st / 1440;
                let r = st % 1440;
                let c = if r == 0 {
                    0
                } else if r <= 60 {
                    f
                } else {
                    f + hh * ((r - 60 + 29) / 30)
                };
                q * d + c.min(d)
            };
            total += fee;
            writeln!(out, "{} {} {}", p, st, fee).unwrap();
        } else {
            writeln!(out, "error {}", i + 1).unwrap();
        }
    }
    writeln!(out, "total {}\ninside {}", total, inside.len()).unwrap();
    for (p, u) in &inside {
        writeln!(out, "{} {}", p, u).unwrap();
    }
    print!("{}", out);
}
