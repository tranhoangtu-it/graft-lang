use std::io::*;
use std::collections::{HashMap, BinaryHeap};
use std::cmp::Reverse;
use std::fmt::Write as W;
fn id<'a>(n: &'a str, m: &mut HashMap<&'a str, usize>, names: &mut Vec<&'a str>) -> usize {
    *m.entry(n).or_insert_with(|| {
        names.push(n);
        names.len() - 1
    })
}
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut it = s.split_ascii_whitespace();
    let mut next = move || it.next().unwrap();
    let r: usize = next().parse().unwrap();
    let st: usize = next().parse().unwrap();
    let o: usize = next().parse().unwrap();
    let mut m = HashMap::new();
    let mut names: Vec<&str> = Vec::new();
    let mut rec: Vec<(usize, i64, Vec<(i64, usize)>)> = Vec::new();
    for _ in 0..r {
        let a = id(next(), &mut m, &mut names);
        let y: i64 = next().parse().unwrap();
        let k: usize = next().parse().unwrap();
        let mut v = Vec::with_capacity(k);
        for _ in 0..k {
            let q: i64 = next().parse().unwrap();
            let i = id(next(), &mut m, &mut names);
            v.push((q, i));
        }
        rec.push((a, y, v));
    }
    let mut stocks = Vec::new();
    for _ in 0..st {
        let a = id(next(), &mut m, &mut names);
        let q: i64 = next().parse().unwrap();
        stocks.push((a, q));
    }
    let mut orders = Vec::new();
    for _ in 0..o {
        let a = id(next(), &mut m, &mut names);
        let q: i64 = next().parse().unwrap();
        orders.push((a, q));
    }
    let n = names.len();
    let mut of = vec![usize::MAX; n];
    let mut users = vec![0usize; n];
    for (x, (a, _, v)) in rec.iter().enumerate() {
        of[*a] = x;
        for &(_, i) in v {
            users[i] += 1;
        }
    }
    let mut stock = vec![0i64; n];
    let mut has = vec![false; n];
    for (a, q) in stocks {
        stock[a] = q;
        has[a] = true;
    }
    let mut dem = vec![0i64; n];
    for (a, q) in orders {
        dem[a] += q;
    }
    let mut runs = vec![0i64; n];
    let mut todo: Vec<usize> = (0..n).filter(|&i| users[i] == 0).collect();
    while let Some(a) = todo.pop() {
        if of[a] == usize::MAX {
            continue;
        }
        let (_, y, v) = &rec[of[a]];
        let need = (dem[a] - stock[a]).max(0);
        runs[a] = need / y + if need % y != 0 { 1 } else { 0 };
        for &(q, i) in v {
            dem[i] += runs[a] * q;
            users[i] -= 1;
            if users[i] == 0 {
                todo.push(i);
            }
        }
    }
    let mut sorted: Vec<usize> = (0..n).collect();
    sorted.sort_by_key(|&i| names[i]);
    let mut out = String::new();
    for &i in &sorted {
        if of[i] == usize::MAX && dem[i] > stock[i] {
            writeln!(out, "buy {} {}", names[i], dem[i] - stock[i]).unwrap();
        }
    }
    let mut wait = vec![0usize; n];
    let mut after: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut heap = BinaryHeap::new();
    for i in 0..n {
        if runs[i] > 0 {
            for &(_, g) in &rec[of[i]].2 {
                if runs[g] > 0 {
                    wait[i] += 1;
                    after[g].push(i);
                }
            }
            if wait[i] == 0 {
                heap.push(Reverse((names[i], i)));
            }
        }
    }
    while let Some(Reverse((name, i))) = heap.pop() {
        writeln!(out, "make {} {} {}", name, runs[i], runs[i] * rec[of[i]].1 - (dem[i] - stock[i])).unwrap();
        for &j in &after[i] {
            wait[j] -= 1;
            if wait[j] == 0 {
                heap.push(Reverse((names[j], j)));
            }
        }
    }
    for &i in &sorted {
        if has[i] && stock[i] > dem[i] {
            writeln!(out, "left {} {}", names[i], stock[i] - dem[i]).unwrap();
        }
    }
    out.push_str("done\n");
    print!("{}", out);
}
