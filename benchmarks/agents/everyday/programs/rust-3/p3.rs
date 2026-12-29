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
    s.split('.').fold(0u32, |a, x| (a << 8) | x.parse::<u32>().unwrap())
}
fn mask(n: u32) -> u32 {
    if n == 0 { 0 } else { u32::MAX << (32 - n) }
}
fn net(s: &str) -> (u32, u32) {
    if s == "any" {
        return (0, 0);
    }
    let (a, n) = s.split_once('/').unwrap();
    let n: u32 = n.parse().unwrap();
    (addr(a) & mask(n), n)
}
fn inn(a: u32, n: (u32, u32)) -> bool {
    a & mask(n.1) == n.0
}
fn covers(a: (u32, u32), b: (u32, u32)) -> bool {
    a.1 <= b.1 && inn(b.0, a)
}
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut it = s.split_ascii_whitespace();
    let r: usize = it.next().unwrap().parse().unwrap();
    let p: usize = it.next().unwrap().parse().unwrap();
    let def = it.next().unwrap();
    let mut rules = Vec::new();
    for _ in 0..r {
        let allow = it.next().unwrap() == "allow";
        let proto = match it.next().unwrap() { "tcp" => 1, "udp" => 2, _ => 0 };
        let src = net(it.next().unwrap());
        let dst = net(it.next().unwrap());
        let ports = it.next().unwrap();
        let (lo, hi) = if ports == "any" {
            (0, 65535)
        } else if let Some((a, b)) = ports.split_once('-') {
            (a.parse().unwrap(), b.parse().unwrap())
        } else {
            let a: u32 = ports.parse().unwrap();
            (a, a)
        };
        rules.push(Rule { allow, proto, src, dst, lo, hi });
    }
    let mut hits = vec![0u64; r];
    let mut out = String::new();
    for _ in 0..p {
        let proto = if it.next().unwrap() == "tcp" { 1 } else { 2 };
        let a = addr(it.next().unwrap());
        let b = addr(it.next().unwrap());
        let port: u32 = it.next().unwrap().parse().unwrap();
        let found = rules.iter().position(|x| {
            (x.proto == 0 || x.proto == proto) && inn(a, x.src) && inn(b, x.dst) && x.lo <= port && port <= x.hi
        });
        match found {
            Some(i) => {
                hits[i] += 1;
                writeln!(out, "{} {}", if rules[i].allow { "allow" } else { "deny" }, i + 1).unwrap();
            }
            None => writeln!(out, "{} default", def).unwrap(),
        }
    }
    for j in 0..r {
        let y = &rules[j];
        write!(out, "rule {} hits {}", j + 1, hits[j]).unwrap();
        if let Some(i) = rules[..j].iter().position(|x| {
            (x.proto == 0 || x.proto == y.proto) && covers(x.src, y.src) && covers(x.dst, y.dst) && x.lo <= y.lo && y.hi <= x.hi
        }) {
            write!(out, " covered {}", i + 1).unwrap();
        }
        out.push('\n');
    }
    print!("{}", out);
}
