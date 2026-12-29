use std::fmt::Write;
use std::io::Read;

struct Rule {
    action: String,
    proto: u8,
    src: (u32, u32),
    dst: (u32, u32),
    port: (u32, u32),
    hits: usize,
}

fn addr(s: &str) -> u32 {
    s.split('.').fold(0u32, |a, x| (a << 8) | x.parse::<u32>().unwrap())
}

fn net(s: &str) -> (u32, u32) {
    if s == "any" {
        return (0, u32::MAX);
    }
    let (a, n) = s.split_once('/').unwrap();
    let n: u32 = n.parse().unwrap();
    let mask = if n == 0 { 0 } else { u32::MAX << (32 - n) };
    let lo = addr(a) & mask;
    (lo, lo | !mask)
}

fn proto(s: &str) -> u8 {
    match s {
        "tcp" => 1,
        "udp" => 2,
        _ => 3,
    }
}

fn holds(a: (u32, u32), b: (u32, u32)) -> bool {
    a.0 <= b.0 && b.1 <= a.1
}

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let mut lines = s.lines();
    let h: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
    let r: usize = h[0].parse().unwrap();
    let p: usize = h[1].parse().unwrap();
    let def = h[2];
    let mut rules: Vec<Rule> = (0..r)
        .map(|_| {
            let f: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
            let port = if f[4] == "any" {
                (0, 65535)
            } else if let Some((a, b)) = f[4].split_once('-') {
                (a.parse().unwrap(), b.parse().unwrap())
            } else {
                let a = f[4].parse().unwrap();
                (a, a)
            };
            Rule { action: f[0].to_string(), proto: proto(f[1]), src: net(f[2]), dst: net(f[3]), port, hits: 0 }
        })
        .collect();
    let mut out = String::new();
    for _ in 0..p {
        let f: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
        let pr = proto(f[0]);
        let a = addr(f[1]);
        let b = addr(f[2]);
        let port: u32 = f[3].parse().unwrap();
        let found = rules.iter().position(|x| {
            x.proto & pr != 0
                && x.src.0 <= a
                && a <= x.src.1
                && x.dst.0 <= b
                && b <= x.dst.1
                && x.port.0 <= port
                && port <= x.port.1
        });
        match found {
            Some(k) => {
                rules[k].hits += 1;
                writeln!(out, "{} {}", rules[k].action, k + 1).unwrap();
            }
            None => writeln!(out, "{} default", def).unwrap(),
        }
    }
    for j in 0..r {
        let y = &rules[j];
        let cover = (0..j).find(|&i| {
            let x = &rules[i];
            x.proto & y.proto == y.proto && holds(x.src, y.src) && holds(x.dst, y.dst) && holds(x.port, y.port)
        });
        write!(out, "rule {} hits {}", j + 1, y.hits).unwrap();
        if let Some(i) = cover {
            write!(out, " covered {}", i + 1).unwrap();
        }
        out.push('\n');
    }
    print!("{}", out);
}
