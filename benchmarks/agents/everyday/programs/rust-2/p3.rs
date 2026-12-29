use std::io::*;
use std::fmt::Write as W;
struct Rule {
    allow: bool,
    proto: u8,
    src: (u32, u32),
    dst: (u32, u32),
    lo: u32,
    hi: u32,
}
fn addr(s: &str) -> u32 {
    s.split('.').fold(0, |a, x| (a << 8) | x.parse::<u32>().unwrap())
}
fn mask(n: u32) -> u32 {
    if n == 0 { 0 } else { u32::MAX << (32 - n) }
}
fn net(s: &str) -> (u32, u32) {
    if s == "any" {
        return (0, 0);
    }
    let (a, n) = s.split_once('/').unwrap();
    (addr(a), n.parse().unwrap())
}
fn has(n: (u32, u32), a: u32) -> bool {
    (a ^ n.0) & mask(n.1) == 0
}
fn sub(i: (u32, u32), j: (u32, u32)) -> bool {
    i.1 <= j.1 && has(i, j.0)
}
fn proto(s: &str) -> u8 {
    match s {
        "tcp" => 1,
        "udp" => 2,
        _ => 3,
    }
}
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut lines = s.lines();
    let h: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
    let r: usize = h[0].parse().unwrap();
    let p: usize = h[1].parse().unwrap();
    let def = h[2];
    let rules: Vec<Rule> = (0..r)
        .map(|_| {
            let v: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
            let (lo, hi) = if v[4] == "any" {
                (0, 65535)
            } else if let Some((a, b)) = v[4].split_once('-') {
                (a.parse().unwrap(), b.parse().unwrap())
            } else {
                let a = v[4].parse().unwrap();
                (a, a)
            };
            Rule { allow: v[0] == "allow", proto: proto(v[1]), src: net(v[2]), dst: net(v[3]), lo, hi }
        })
        .collect();
    let mut hits = vec![0usize; r];
    let mut o = String::new();
    for _ in 0..p {
        let v: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
        let pr = proto(v[0]);
        let a = addr(v[1]);
        let b = addr(v[2]);
        let port: u32 = v[3].parse().unwrap();
        let m = rules.iter().position(|x| x.proto & pr != 0 && x.lo <= port && port <= x.hi && has(x.src, a) && has(x.dst, b));
        match m {
            Some(i) => {
                hits[i] += 1;
                writeln!(o, "{} {}", if rules[i].allow { "allow" } else { "deny" }, i + 1).unwrap();
            }
            None => writeln!(o, "{} default", def).unwrap(),
        }
    }
    for j in 0..r {
        let y = &rules[j];
        let c = rules[..j].iter().position(|x| x.proto & y.proto == y.proto && x.lo <= y.lo && y.hi <= x.hi && sub(x.src, y.src) && sub(x.dst, y.dst));
        write!(o, "rule {} hits {}", j + 1, hits[j]).unwrap();
        if let Some(i) = c {
            write!(o, " covered {}", i + 1).unwrap();
        }
        o.push('\n');
    }
    print!("{}", o);
}
