use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::io::*;
use std::fmt::Write as W;
#[derive(Default)]
struct Item<'a> {
    name: &'a str,
    y: i64,
    ing: Vec<(usize, i64)>,
    stock: Option<i64>,
    demand: i64,
}
fn id<'a>(n: &'a str, m: &mut HashMap<&'a str, usize>, v: &mut Vec<Item<'a>>) -> usize {
    *m.entry(n).or_insert_with(|| {
        v.push(Item { name: n, ..Default::default() });
        v.len() - 1
    })
}
fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut lines = s.lines();
    let h: Vec<usize> = lines.next().unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let mut m = HashMap::new();
    let mut v: Vec<Item> = Vec::new();
    for _ in 0..h[0] {
        let mut t = lines.next().unwrap().split_whitespace();
        let i = id(t.next().unwrap(), &mut m, &mut v);
        let y = t.next().unwrap().parse().unwrap();
        let k: usize = t.next().unwrap().parse().unwrap();
        for _ in 0..k {
            let q: i64 = t.next().unwrap().parse().unwrap();
            let j = id(t.next().unwrap(), &mut m, &mut v);
            v[i].ing.push((j, q));
        }
        v[i].y = y;
    }
    for l in 0..h[1] + h[2] {
        let mut t = lines.next().unwrap().split_whitespace();
        let i = id(t.next().unwrap(), &mut m, &mut v);
        let q: i64 = t.next().unwrap().parse().unwrap();
        if l < h[1] {
            v[i].stock = Some(q);
        } else {
            v[i].demand += q;
        }
    }
    let n = v.len();
    let mut users = vec![0usize; n];
    for it in &v {
        for &(j, _) in &it.ing {
            users[j] += 1;
        }
    }
    let mut stack: Vec<usize> = (0..n).filter(|&i| users[i] == 0).collect();
    let mut need = vec![0i64; n];
    let mut runs = vec![0i64; n];
    while let Some(i) = stack.pop() {
        need[i] = (v[i].demand - v[i].stock.unwrap_or(0)).max(0);
        if v[i].y > 0 {
            runs[i] = (need[i] + v[i].y - 1) / v[i].y;
        }
        for k in 0..v[i].ing.len() {
            let (j, q) = v[i].ing[k];
            v[j].demand += runs[i] * q;
            users[j] -= 1;
            if users[j] == 0 {
                stack.push(j);
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| v[i].name);
    let mut o = String::new();
    for &i in &order {
        if v[i].y == 0 && need[i] > 0 {
            writeln!(o, "buy {} {}", v[i].name, need[i]).unwrap();
        }
    }
    let mut wait = vec![0usize; n];
    let mut rev: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut heap = BinaryHeap::new();
    for i in 0..n {
        if runs[i] > 0 {
            for &(j, _) in &v[i].ing {
                if runs[j] > 0 {
                    wait[i] += 1;
                    rev[j].push(i);
                }
            }
            if wait[i] == 0 {
                heap.push(Reverse((v[i].name, i)));
            }
        }
    }
    while let Some(Reverse((name, i))) = heap.pop() {
        writeln!(o, "make {} {} {}", name, runs[i], runs[i] * v[i].y - need[i]).unwrap();
        for &u in &rev[i] {
            wait[u] -= 1;
            if wait[u] == 0 {
                heap.push(Reverse((v[u].name, u)));
            }
        }
    }
    for &i in &order {
        if let Some(st) = v[i].stock {
            if st > v[i].demand {
                writeln!(o, "left {} {}", v[i].name, st - v[i].demand).unwrap();
            }
        }
    }
    o.push_str("done\n");
    print!("{}", o);
}
