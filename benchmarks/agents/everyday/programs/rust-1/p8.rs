use std::fmt::Write;
use std::io::Read;

#[derive(Clone)]
struct Win<'a> {
    id: &'a str,
    x: i64,
    y: i64,
    w: i64,
    h: i64,
}

fn num(s: &str) -> i64 {
    s.parse().unwrap()
}

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let mut lines = s.lines();
    let head: Vec<i64> = lines.next().unwrap().split_whitespace().map(num).collect();
    let (sw, sh, n) = (head[0], head[1], head[2]);
    let mut stack: Vec<Win> = Vec::new(); // bottom to top
    let mut out = String::new();
    for k in 1..=n {
        let f: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
        if f[0] == "click" {
            let (x, y) = (num(f[1]), num(f[2]));
            let found = if x >= 0 && x < sw && y >= 0 && y < sh {
                stack.iter().rposition(|a| a.x <= x && x < a.x + a.w && a.y <= y && y < a.y + a.h)
            } else {
                None
            };
            match found {
                Some(i) => {
                    let a = stack.remove(i);
                    writeln!(out, "hit {}", a.id).unwrap();
                    stack.push(a);
                }
                None => out.push_str("miss\n"),
            }
            continue;
        }
        let at = stack.iter().position(|a| a.id == f[1]);
        match (f[0], at) {
            ("open", None) => stack.push(Win { id: f[1], x: num(f[2]), y: num(f[3]), w: num(f[4]), h: num(f[5]) }),
            ("close", Some(i)) => {
                stack.remove(i);
            }
            ("raise", Some(i)) => {
                let a = stack.remove(i);
                stack.push(a);
            }
            ("lower", Some(i)) => {
                let a = stack.remove(i);
                stack.insert(0, a);
            }
            ("move", Some(i)) => {
                stack[i].x = num(f[2]);
                stack[i].y = num(f[3]);
            }
            _ => writeln!(out, "error {}", k).unwrap(),
        }
    }
    // clipped rectangles, top to bottom
    let rects: Vec<(i64, i64, i64, i64)> = stack
        .iter()
        .rev()
        .map(|a| (a.x.max(0), (a.x + a.w).min(sw), a.y.max(0), (a.y + a.h).min(sh)))
        .collect();
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for r in &rects {
        if r.0 < r.1 && r.2 < r.3 {
            xs.push(r.0);
            xs.push(r.1);
            ys.push(r.2);
            ys.push(r.3);
        }
    }
    xs.sort();
    xs.dedup();
    ys.sort();
    ys.dedup();
    let spans: Vec<(usize, usize)> = rects
        .iter()
        .map(|r| {
            if r.0 < r.1 && r.2 < r.3 {
                (ys.binary_search(&r.2).unwrap(), ys.binary_search(&r.3).unwrap())
            } else {
                (0, 0)
            }
        })
        .collect();
    let mut area = vec![0i64; rects.len()];
    let mut next: Vec<usize> = vec![0; ys.len() + 1];
    fn find(next: &mut [usize], mut x: usize) -> usize {
        while next[x] != x {
            next[x] = next[next[x]];
            x = next[x];
        }
        x
    }
    for sl in xs.windows(2) {
        for (i, v) in next.iter_mut().enumerate() {
            *v = i;
        }
        let dx = sl[1] - sl[0];
        for (i, r) in rects.iter().enumerate() {
            if r.0 > sl[0] || r.1 < sl[1] || r.0 >= r.1 || r.2 >= r.3 {
                continue;
            }
            let (a, b) = spans[i];
            let mut y = find(&mut next, a);
            while y < b {
                area[i] += dx * (ys[y + 1] - ys[y]);
                next[y] = y + 1;
                y = find(&mut next, y + 1);
            }
        }
    }
    let mut desk = sw * sh;
    for (i, a) in stack.iter().rev().enumerate() {
        writeln!(out, "{} {}", a.id, area[i]).unwrap();
        desk -= area[i];
    }
    writeln!(out, "desktop {}", desk).unwrap();
    print!("{}", out);
}
