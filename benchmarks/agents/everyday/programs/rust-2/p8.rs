use std::io::*;
use std::fmt::Write as W;
struct Win<'a> {
    id: &'a str,
    x: i64,
    y: i64,
    w: i64,
    h: i64,
}
fn find(p: &mut [u16], mut i: usize) -> usize {
    while p[i] as usize != i {
        p[i] = p[p[i] as usize];
        i = p[i] as usize;
    }
    i
}
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut lines = s.lines();
    let hd: Vec<i64> = lines.next().unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let (sw, sh, n) = (hd[0], hd[1], hd[2]);
    let mut st: Vec<Win> = Vec::new();
    let mut o = String::new();
    for k in 1..=n {
        let v: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
        let num = |i: usize| -> i64 { v[i].parse().unwrap() };
        if v[0] == "click" {
            let (x, y) = (num(1), num(2));
            let mut hit = None;
            if x >= 0 && x < sw && y >= 0 && y < sh {
                hit = st.iter().rposition(|a| x >= a.x && x < a.x + a.w && y >= a.y && y < a.y + a.h);
            }
            match hit {
                Some(i) => {
                    let a = st.remove(i);
                    writeln!(o, "hit {}", a.id).unwrap();
                    st.push(a);
                }
                None => o.push_str("miss\n"),
            }
            continue;
        }
        let pos = st.iter().position(|a| a.id == v[1]);
        match (v[0], pos) {
            ("open", None) => st.push(Win { id: v[1], x: num(2), y: num(3), w: num(4), h: num(5) }),
            ("close", Some(i)) => {
                st.remove(i);
            }
            ("raise", Some(i)) => {
                let a = st.remove(i);
                st.push(a);
            }
            ("lower", Some(i)) => {
                let a = st.remove(i);
                st.insert(0, a);
            }
            ("move", Some(i)) => {
                st[i].x = num(2);
                st[i].y = num(3);
            }
            _ => writeln!(o, "error {}", k).unwrap(),
        }
    }
    let rects: Vec<(i64, i64, i64, i64)> = st
        .iter()
        .map(|a| (a.x.max(0).min(sw), (a.x + a.w).max(0).min(sw), a.y.max(0).min(sh), (a.y + a.h).max(0).min(sh)))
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
    let nx = xs.len() - 1;
    let ny = ys.len();
    let mut next: Vec<u16> = Vec::with_capacity(nx * ny);
    for _ in 0..nx {
        next.extend((0..ny).map(|i| i as u16));
    }
    let mut covered = 0i64;
    for (a, r) in st.iter().zip(&rects).rev() {
        let x0 = xs.binary_search(&r.0).unwrap();
        let x1 = xs.binary_search(&r.1).unwrap();
        let y0 = ys.binary_search(&r.2).unwrap();
        let y1 = ys.binary_search(&r.3).unwrap();
        let mut area = 0i64;
        for i in x0..x1 {
            let row = &mut next[i * ny..(i + 1) * ny];
            let dx = xs[i + 1] - xs[i];
            let mut sum = 0i64;
            let mut j = find(row, y0);
            while j < y1 {
                sum += ys[j + 1] - ys[j];
                row[j] = (j + 1) as u16;
                j = find(row, j + 1);
            }
            area += sum * dx;
        }
        covered += area;
        writeln!(o, "{} {}", a.id, area).unwrap();
    }
    writeln!(o, "desktop {}", sw * sh - covered).unwrap();
    print!("{}", o);
}
