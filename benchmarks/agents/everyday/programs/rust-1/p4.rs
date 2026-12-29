use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::fmt::Write;
use std::io::Read;

#[derive(Default)]
struct Item<'a> {
    name: &'a str,
    yld: i64,
    ing: Vec<(usize, i64)>,
    stock: Option<i64>,
    demand: i64,
    runs: i64,
    spare: i64,
}

fn id<'a>(map: &mut HashMap<&'a str, usize>, items: &mut Vec<Item<'a>>, n: &'a str) -> usize {
    *map.entry(n).or_insert_with(|| {
        items.push(Item { name: n, ..Default::default() });
        items.len() - 1
    })
}

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let mut lines = s.lines();
    let h: Vec<usize> = lines.next().unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let mut map = HashMap::new();
    let mut items: Vec<Item> = Vec::new();
    for _ in 0..h[0] {
        let mut f = lines.next().unwrap().split_whitespace();
        let n = f.next().unwrap();
        let x = id(&mut map, &mut items, n);
        items[x].yld = f.next().unwrap().parse().unwrap();
        let k: usize = f.next().unwrap().parse().unwrap();
        for _ in 0..k {
            let q: i64 = f.next().unwrap().parse().unwrap();
            let i = id(&mut map, &mut items, f.next().unwrap());
            items[x].ing.push((i, q));
        }
    }
    for part in 0..2 {
        for _ in 0..h[1 + part] {
            let mut f = lines.next().unwrap().split_whitespace();
            let x = id(&mut map, &mut items, f.next().unwrap());
            let q: i64 = f.next().unwrap().parse().unwrap();
            if part == 0 {
                items[x].stock = Some(q);
            } else {
                items[x].demand += q;
            }
        }
    }
    let n = items.len();
    let mut users = vec![0usize; n];
    for it in &items {
        for &(i, _) in &it.ing {
            users[i] += 1;
        }
    }
    let mut todo: Vec<usize> = (0..n).filter(|&i| users[i] == 0).collect();
    let mut buys: Vec<(&str, i64)> = Vec::new();
    while let Some(x) = todo.pop() {
        let need = (items[x].demand - items[x].stock.unwrap_or(0)).max(0);
        if items[x].yld > 0 {
            let y = items[x].yld;
            let runs = (need + y - 1) / y;
            items[x].runs = runs;
            items[x].spare = runs * y - need;
        } else if need > 0 {
            buys.push((items[x].name, need));
        }
        let runs = items[x].runs;
        for k in 0..items[x].ing.len() {
            let (i, q) = items[x].ing[k];
            items[i].demand += runs * q;
            users[i] -= 1;
            if users[i] == 0 {
                todo.push(i);
            }
        }
    }
    let mut out = String::new();
    buys.sort();
    for (nm, q) in buys {
        writeln!(out, "buy {} {}", nm, q).unwrap();
    }
    let mut wait = vec![0usize; n];
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut heap = BinaryHeap::new();
    for x in 0..n {
        if items[x].runs == 0 {
            continue;
        }
        for &(i, _) in &items[x].ing {
            if items[i].runs > 0 {
                wait[x] += 1;
                next[i].push(x);
            }
        }
        if wait[x] == 0 {
            heap.push(Reverse((items[x].name, x)));
        }
    }
    while let Some(Reverse((nm, x))) = heap.pop() {
        writeln!(out, "make {} {} {}", nm, items[x].runs, items[x].spare).unwrap();
        for &u in &next[x] {
            wait[u] -= 1;
            if wait[u] == 0 {
                heap.push(Reverse((items[u].name, u)));
            }
        }
    }
    let mut left: Vec<(&str, i64)> = items
        .iter()
        .filter_map(|it| match it.stock {
            Some(q) if q > it.demand => Some((it.name, q - it.demand)),
            _ => None,
        })
        .collect();
    left.sort();
    for (nm, q) in left {
        writeln!(out, "left {} {}", nm, q).unwrap();
    }
    out.push_str("done\n");
    print!("{}", out);
}
