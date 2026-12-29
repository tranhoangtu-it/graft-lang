use std::io::*;
use std::fmt::Write as W;
struct Win<'a> {
    id: &'a str,
    x: i64,
    y: i64,
    w: i64,
    h: i64,
}
fn find(p: &mut [u32], mut i: usize) -> usize {
    while p[i] as usize != i {
        p[i] = p[p[i] as usize];
        i = p[i] as usize;
    }
    i
}
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut it = s.split_ascii_whitespace();
    let mut next = move || it.next().unwrap();
    let sw: i64 = next().parse().unwrap();
    let sh: i64 = next().parse().unwrap();
    let n: usize = next().parse().unwrap();
    // bottom first
    let mut st: Vec<Win> = Vec::new();
    let mut out = String::new();
    for k in 1..=n {
        let op = next();
        if op == "click" {
            let x: i64 = next().parse().unwrap();
            let y: i64 = next().parse().unwrap();
            let found = if x >= 0 && x < sw && y >= 0 && y < sh {
                st.iter().rposition(|a| x >= a.x && x < a.x + a.w && y >= a.y && y < a.y + a.h)
            } else {
                None
            };
            match found {
                Some(i) => {
                    let a = st.remove(i);
                    writeln!(out, "hit {}", a.id).unwrap();
                    st.push(a);
                }
                None => out.push_str("miss\n"),
            }
            continue;
        }
        let id = next();
        let pos = st.iter().position(|a| a.id == id);
        let mut num = || -> i64 { next().parse().unwrap() };
        match op {
            "open" => {
                let (x, y, w, h) = (num(), num(), num(), num());
                if pos.is_some() {
                    writeln!(out, "error {}", k).unwrap();
                } else {
                    st.push(Win { id, x, y, w, h });
                }
            }
            "move" => {
                let (x, y) = (num(), num());
                match pos {
                    Some(i) => {
                        st[i].x = x;
                        st[i].y = y;
                    }
                    None => writeln!(out, "error {}", k).unwrap(),
                }
            }
            _ => match pos {
                Some(i) => {
                    let a = st.remove(i);
                    if op == "raise" {
                        st.push(a);
                    } else if op == "lower" {
                        st.insert(0, a);
                    }
                }
                None => writeln!(out, "error {}", k).unwrap(),
            },
        }
    }
    let rects: Vec<(i64, i64, i64, i64)> = st
        .iter()
        .map(|a| {
            (a.x.max(0).min(sw), (a.x + a.w).max(0).min(sw), a.y.max(0).min(sh), (a.y + a.h).max(0).min(sh))
        })
        .collect();
    let mut xs = vec![0, sw];
    let mut ys = vec![0, sh];
    for r in &rects {
        xs.push(r.0);
        xs.push(r.1);
        ys.push(r.2);
        ys.push(r.3);
    }
    xs.sort();
    xs.dedup();
    ys.sort();
    ys.dedup();
    let ny = ys.len();
    let mut par: Vec<Vec<u32>> = (0..xs.len()).map(|_| (0..ny as u32).collect()).collect();
    let mut covered = 0i64;
    for (a, r) in st.iter().zip(&rects).rev() {
        let x0 = xs.binary_search(&r.0).unwrap();
        let x1 = xs.binary_search(&r.1).unwrap();
        let y0 = ys.binary_search(&r.2).unwrap();
        let y1 = ys.binary_search(&r.3).unwrap();
        let mut area = 0i64;
        for i in x0..x1 {
            let dx = xs[i + 1] - xs[i];
            let p = &mut par[i];
            let mut j = find(p, y0);
            while j < y1 {
                area += dx * (ys[j + 1] - ys[j]);
                p[j] = j as u32 + 1;
                j = find(p, j + 1);
            }
        }
        covered += area;
        writeln!(out, "{} {}", a.id, area).unwrap();
    }
    writeln!(out, "desktop {}", sw * sh - covered).unwrap();
    print!("{}", out);
}
