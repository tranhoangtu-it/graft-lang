use std::collections::BTreeMap;
use std::io::*;
use std::fmt::Write as W;
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut lines = s.lines();
    let h: Vec<i64> = lines.next().unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let (g, f, hh, d) = (h[0], h[1], h[2], h[3]);
    let mut inside: BTreeMap<&str, i64> = BTreeMap::new();
    let mut o = String::new();
    let mut total = 0i64;
    for (k, l) in lines.enumerate() {
        let v: Vec<&str> = l.split_whitespace().collect();
        let t: i64 = v[0].parse().unwrap();
        let p = v[2];
        if v[1] == "in" {
            if inside.contains_key(p) {
                writeln!(o, "error {}", k + 1).unwrap();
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
                let c = if r == 0 { 0 } else if r <= 60 { f } else { f + hh * ((r - 60 + 29) / 30) };
                q * d + d.min(c)
            };
            total += fee;
            writeln!(o, "{} {} {}", p, st, fee).unwrap();
        } else {
            writeln!(o, "error {}", k + 1).unwrap();
        }
    }
    writeln!(o, "total {}", total).unwrap();
    writeln!(o, "inside {}", inside.len()).unwrap();
    for (p, u) in &inside {
        writeln!(o, "{} {}", p, u).unwrap();
    }
    print!("{}", o);
}
