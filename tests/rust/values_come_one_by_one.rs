use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

fn say(s: &str, n: i64) -> i64 {
    println!("{s}{n}");
    n
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Task {
    name: String,
    size: i64,
}

fn parse(s: &str) -> Result<i64, String> {
    println!("parse {s}");
    s.parse::<i64>().map_err(|e| format!("{s}: {e}"))
}

fn main() {
    let seen = Cell::new(0);
    let v = vec![4i64, 1, 3, 2];
    let r = v.iter().map(|x| { seen.set(seen.get() + 1); x * 2 }).find(|x| *x < 5);
    println!("{r:?} {}", seen.get());
    let r = v.iter().map(|x| x * seen.get()).take_while(|x| { seen.set(seen.get() + 1); *x < 9 }).count();
    println!("{r} {}", seen.get());
    let limit = v.iter().filter(|x| **x > seen.get()).map(|x| { seen.set(0); *x }).collect::<Vec<_>>();
    println!("{limit:?}");
    let idx = [0usize, 2, 9];
    println!("{:?}", idx.iter().map(|i| v[*i]).take(2).sum::<i64>());
    println!("{:?}", idx.iter().map(|i| v[*i]).any(|x| x == 3));
    let mut made = Vec::new();
    let r = v.iter().map(|x| { made.push(*x); *x }).skip_while(|x| *x != 3).next();
    println!("{r:?} {made:?}");
    let words = ["7", "8", "x", "9"];
    let r: Result<Vec<i64>, String> = words.iter().map(|w| parse(w)).collect();
    println!("{r:?}");
    let r: Result<i64, String> = words.iter().map(|w| parse(w)).sum();
    println!("{r:?}");
    let r: Option<i64> = words.iter().map(|w| parse(w).ok()).map(|x| x.map(|x| x + 1)).product();
    println!("{r:?}");
    for (i, x) in words.iter().map(|w| parse(w)).enumerate() {
        println!("round {i}");
        match x { Ok(n) => println!("{n}"), Err(e) => { println!("{e}"); break; } }
    }
    let tasks = vec![Task { name: "b".into(), size: 2 }, Task { name: "a".into(), size: 5 }, Task { name: "c".into(), size: 1 }];
    println!("{:?}", tasks.iter().filter(|t| say("size", t.size) > 1).max_by_key(|t| say("key", t.size)));
    println!("{:?}", tasks.iter().filter(|t| say("size", t.size) > 1).min());
    println!("{:?}", tasks.iter().map(|t| Task { name: t.name.clone(), size: say("new", t.size) }).max_by(|a, b| a.size.cmp(&b.size)));
    let (big, small): (Vec<Task>, Vec<Task>) = tasks.iter().cloned().map(|t| { say("t", t.size); t }).partition(|t| say("p", t.size) > 1);
    println!("{} {}", big.len(), small.len());
    println!("{:?}", tasks.iter().rev().map(|t| say("back", t.size)).next());
    println!("{:?}", tasks.iter().map(|t| say("back", t.size)).rfind(|s| *s > 1));
    println!("{:?}", tasks.iter().map(|t| say("back", t.size)).nth_back(1));
    let mut m: BTreeMap<String, i64> = BTreeMap::new();
    m.insert("one".into(), 1);
    m.insert("two".into(), 2);
    println!("{:?}", m.iter().map(|(k, v)| { println!("{k}"); v * 2 }).find(|v| *v > 0));
    println!("{:?}", m.values().map(|v| 2 / (2 - v)).next());
    println!("{:?}", m.keys().filter(|k| { println!("{k}"); k.len() == 3 }).last());
    for (k, v) in m.iter().filter(|(_, v)| say("v", **v) > 1) { println!("{k} {v}"); }
    let q: VecDeque<i64> = v.iter().copied().collect();
    println!("{:?}", q.iter().map(|x| say("q", *x)).position(|x| x == 1));
    let mut left = HashSet::new();
    println!("{:?}", v.iter().chain(&v).filter(|x| left.insert(**x)).map(|x| say("once", *x)).take(5).collect::<Vec<_>>());
    let mut h: HashMap<i64, i64> = HashMap::new();
    v.iter().map(|x| say("h", *x)).for_each(|x| { *h.entry(x % 2).or_insert(0) += x; println!("n{}", h.len()); });
    println!("{}", h[&0]);
    let total: i64 = (1..=4).map(|x| say("r", x)).filter(|x| x % 2 == 0).map(|x| say("s", x)).sum();
    println!("{total}");
    println!("{:?}", (1..1_000_000_000_000i64).map(|x| x * x).filter(|x| say("big", *x) > 3).next());
    println!("{:?}", "a1b2".chars().filter(|c| { println!("{c}"); c.is_ascii_digit() }).map(|c| c.to_digit(10).unwrap()).next());
    let mut n = 0;
    let r = loop { n += 1; if let Some(x) = v.iter().map(|x| say("in", *x)).find(|x| *x == n) { break x; } };
    println!("{r}");
    if v.iter().map(|x| 6 / (x - 3)).any(|x| x == 6) { println!("yes"); }
}
