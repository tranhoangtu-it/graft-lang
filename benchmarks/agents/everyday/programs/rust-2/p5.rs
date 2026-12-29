use std::collections::HashMap;
use std::io::*;
use std::fmt::Write as W;
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut t = s.split_ascii_whitespace();
    let n: usize = t.next().unwrap().parse().unwrap();
    let q: usize = t.next().unwrap().parse().unwrap();
    let mut id = HashMap::new();
    let mut male = vec![false; n];
    let mut pn = vec![""; n];
    for i in 0..n {
        id.insert(t.next().unwrap(), i);
        male[i] = t.next().unwrap() == "m";
        pn[i] = t.next().unwrap();
    }
    const L: usize = 17;
    let mut kids = vec![Vec::new(); n];
    let mut order = Vec::new();
    let mut par: Vec<usize> = (0..n).collect();
    for i in 0..n {
        if pn[i] == "-" {
            order.push(i);
        } else {
            par[i] = id[pn[i]];
            kids[par[i]].push(i);
        }
    }
    let mut dep = vec![0usize; n];
    let mut root: Vec<usize> = (0..n).collect();
    let mut h = 0;
    while h < order.len() {
        let x = order[h];
        h += 1;
        for &c in &kids[x] {
            dep[c] = dep[x] + 1;
            root[c] = root[x];
            order.push(c);
        }
    }
    let mut up = vec![par];
    for k in 1..L {
        let next: Vec<usize> = (0..n).map(|i| up[k - 1][up[k - 1][i]]).collect();
        up.push(next);
    }
    let mut o = String::new();
    for _ in 0..q {
        let a0 = id[t.next().unwrap()];
        let b0 = id[t.next().unwrap()];
        if root[a0] != root[b0] {
            o.push_str("unrelated\n");
            continue;
        }
        let (mut x, mut y) = (a0, b0);
        if dep[x] < dep[y] {
            std::mem::swap(&mut x, &mut y);
        }
        let d = dep[x] - dep[y];
        for k in 0..L {
            if d >> k & 1 == 1 {
                x = up[k][x];
            }
        }
        if x != y {
            for k in (0..L).rev() {
                if up[k][x] != up[k][y] {
                    x = up[k][x];
                    y = up[k][y];
                }
            }
            x = up[0][x];
        }
        let a = dep[a0] - dep[x];
        let b = dep[b0] - dep[x];
        let w = |m: &'static str, f: &'static str| if male[a0] { m } else { f };
        let line = match (a, b) {
            (0, 0) => "self".to_string(),
            (0, 1) => w("father", "mother").to_string(),
            (0, 2) => w("grandfather", "grandmother").to_string(),
            (0, _) => format!("{}x {}", b - 2, w("great-grandfather", "great-grandmother")),
            (1, 0) => w("son", "daughter").to_string(),
            (2, 0) => w("grandson", "granddaughter").to_string(),
            (_, 0) => format!("{}x {}", a - 2, w("great-grandson", "great-granddaughter")),
            (1, 1) => w("brother", "sister").to_string(),
            (1, 2) => w("uncle", "aunt").to_string(),
            (1, _) => format!("{}x {}", b - 2, w("great-uncle", "great-aunt")),
            (2, 1) => w("nephew", "niece").to_string(),
            (_, 1) => format!("{}x {}", a - 2, w("great-nephew", "great-niece")),
            _ => {
                let dd = a.min(b) - 1;
                let e = if a > b { a - b } else { b - a };
                if e == 0 { format!("cousin {}", dd) } else { format!("cousin {} removed {}", dd, e) }
            }
        };
        writeln!(o, "{}", line).unwrap();
    }
    print!("{}", o);
}
