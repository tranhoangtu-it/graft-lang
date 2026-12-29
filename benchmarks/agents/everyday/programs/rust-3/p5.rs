use std::io::*;
use std::collections::HashMap;
use std::fmt::Write as W;
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut it = s.split_ascii_whitespace();
    let n: usize = it.next().unwrap().parse().unwrap();
    let q: usize = it.next().unwrap().parse().unwrap();
    let mut m = HashMap::new();
    let mut male = vec![false; n];
    let mut pn = Vec::with_capacity(n);
    for i in 0..n {
        m.insert(it.next().unwrap(), i);
        male[i] = it.next().unwrap() == "m";
        pn.push(it.next().unwrap());
    }
    let par: Vec<usize> = (0..n).map(|i| if pn[i] == "-" { i } else { m[pn[i]] }).collect();
    let mut kids = vec![Vec::new(); n];
    let mut order = Vec::with_capacity(n);
    let mut root = vec![0; n];
    let mut dep = vec![0usize; n];
    for i in 0..n {
        if par[i] == i {
            root[i] = i;
            order.push(i);
        } else {
            kids[par[i]].push(i);
        }
    }
    let mut h = 0;
    while h < order.len() {
        let x = order[h];
        h += 1;
        for &c in &kids[x] {
            root[c] = root[x];
            dep[c] = dep[x] + 1;
            order.push(c);
        }
    }
    let mut up = vec![par.clone()];
    for k in 1..17 {
        let v: Vec<usize> = (0..n).map(|i| up[k - 1][up[k - 1][i]]).collect();
        up.push(v);
    }
    let mut out = String::new();
    for _ in 0..q {
        let a = m[it.next().unwrap()];
        let b = m[it.next().unwrap()];
        if root[a] != root[b] {
            out.push_str("unrelated\n");
            continue;
        }
        let (mut x, mut y) = (a, b);
        if dep[x] < dep[y] {
            std::mem::swap(&mut x, &mut y);
        }
        let d = dep[x] - dep[y];
        for k in 0..17 {
            if d >> k & 1 == 1 {
                x = up[k][x];
            }
        }
        if x != y {
            for k in (0..17).rev() {
                if up[k][x] != up[k][y] {
                    x = up[k][x];
                    y = up[k][y];
                }
            }
            x = par[x];
        }
        let u = dep[a] - dep[x];
        let v = dep[b] - dep[x];
        let w = |p: &'static str, r: &'static str| if male[a] { p } else { r };
        let line = match (u, v) {
            (0, 0) => "self".to_string(),
            (0, 1) => w("father", "mother").to_string(),
            (0, 2) => w("grandfather", "grandmother").to_string(),
            (0, _) => format!("{}x great-{}", v - 2, w("grandfather", "grandmother")),
            (1, 0) => w("son", "daughter").to_string(),
            (2, 0) => w("grandson", "granddaughter").to_string(),
            (_, 0) => format!("{}x great-{}", u - 2, w("grandson", "granddaughter")),
            (1, 1) => w("brother", "sister").to_string(),
            (1, 2) => w("uncle", "aunt").to_string(),
            (1, _) => format!("{}x great-{}", v - 2, w("uncle", "aunt")),
            (2, 1) => w("nephew", "niece").to_string(),
            (_, 1) => format!("{}x great-{}", u - 2, w("nephew", "niece")),
            _ => {
                let c = u.min(v) - 1;
                let e = u.max(v) - u.min(v);
                if e == 0 { format!("cousin {}", c) } else { format!("cousin {} removed {}", c, e) }
            }
        };
        writeln!(out, "{}", line).unwrap();
    }
    print!("{}", out);
}
