use std::collections::HashMap;
use std::fmt::Write;
use std::io::Read;

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let mut lines = s.lines();
    let h: Vec<usize> = lines.next().unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let (n, q) = (h[0], h[1]);
    let persons: Vec<Vec<&str>> = (0..n).map(|_| lines.next().unwrap().split_whitespace().collect()).collect();
    let map: HashMap<&str, usize> = persons.iter().enumerate().map(|(i, p)| (p[0], i)).collect();
    let male: Vec<bool> = persons.iter().map(|p| p[1] == "m").collect();
    let par: Vec<usize> = persons
        .iter()
        .enumerate()
        .map(|(i, p)| if p[2] == "-" { i } else { map[p[2]] })
        .collect();
    let mut kids = vec![Vec::new(); n];
    let mut order = Vec::with_capacity(n);
    for i in 0..n {
        if par[i] == i {
            order.push(i);
        } else {
            kids[par[i]].push(i);
        }
    }
    let mut depth = vec![0usize; n];
    let mut root: Vec<usize> = (0..n).collect();
    let mut k = 0;
    while k < order.len() {
        let x = order[k];
        k += 1;
        for &c in &kids[x] {
            depth[c] = depth[x] + 1;
            root[c] = root[x];
            order.push(c);
        }
    }
    let mut up = vec![par];
    for l in 1..17 {
        let prev = &up[l - 1];
        let nx: Vec<usize> = (0..n).map(|i| prev[prev[i]]).collect();
        up.push(nx);
    }
    let lift = |mut x: usize, d: usize| {
        for l in 0..17 {
            if d >> l & 1 == 1 {
                x = up[l][x];
            }
        }
        x
    };
    let mut out = String::new();
    for _ in 0..q {
        let line = lines.next().unwrap();
        let (an, bn) = line.split_once(' ').unwrap();
        let (a0, b0) = (map[an], map[bn]);
        if root[a0] != root[b0] {
            out.push_str("unrelated\n");
            continue;
        }
        let m = depth[a0].min(depth[b0]);
        let mut x = lift(a0, depth[a0] - m);
        let mut y = lift(b0, depth[b0] - m);
        if x != y {
            for l in (0..17).rev() {
                if up[l][x] != up[l][y] {
                    x = up[l][x];
                    y = up[l][y];
                }
            }
            x = up[0][x];
        }
        let a = depth[a0] - depth[x];
        let b = depth[b0] - depth[x];
        let pick = |m: &'static str, f: &'static str| if male[a0] { m } else { f };
        match (a, b) {
            (0, 0) => out.push_str("self"),
            (0, 1) => out.push_str(pick("father", "mother")),
            (0, 2) => out.push_str(pick("grandfather", "grandmother")),
            (0, _) => write!(out, "{}x great-{}", b - 2, pick("grandfather", "grandmother")).unwrap(),
            (1, 0) => out.push_str(pick("son", "daughter")),
            (2, 0) => out.push_str(pick("grandson", "granddaughter")),
            (_, 0) => write!(out, "{}x great-{}", a - 2, pick("grandson", "granddaughter")).unwrap(),
            (1, 1) => out.push_str(pick("brother", "sister")),
            (1, 2) => out.push_str(pick("uncle", "aunt")),
            (1, _) => write!(out, "{}x great-{}", b - 2, pick("uncle", "aunt")).unwrap(),
            (2, 1) => out.push_str(pick("nephew", "niece")),
            (_, 1) => write!(out, "{}x great-{}", a - 2, pick("nephew", "niece")).unwrap(),
            _ => {
                let d = a.min(b) - 1;
                let e = a.max(b) - a.min(b);
                write!(out, "cousin {}", d).unwrap();
                if e != 0 {
                    write!(out, " removed {}", e).unwrap();
                }
            }
        }
        out.push('\n');
    }
    print!("{}", out);
}
