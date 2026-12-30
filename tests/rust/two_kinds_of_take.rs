use std::collections::{BTreeMap, BTreeSet, HashSet};

struct Pool {
    free: BTreeSet<u32>,
    used: Vec<u32>,
}
impl Pool {
    fn take(&mut self, n: usize) -> Vec<u32> {
        let got: Vec<u32> = self.free.iter().take(n).copied().collect();
        for g in &got {
            self.free.take(g);
            self.used.push(*g);
        }
        got
    }
    fn give(&mut self, x: u32) -> bool {
        self.used.retain(|y| *y != x);
        self.free.insert(x)
    }
}
fn firsts(it: impl Iterator<Item = u32>, n: usize) -> Vec<u32> {
    it.take(n).collect()
}
fn get(s: &BTreeSet<u32>, x: &u32) -> Option<u32> {
    s.get(x).copied()
}
fn take_it(s: &mut BTreeSet<u32>, x: u32) -> Option<u32> {
    let key = &x;
    s.take(key)
}

fn main() {
    let mut p = Pool {
        free: (1..=6).collect(),
        used: vec![],
    };
    let k = 2;
    println!("{:?} {:?}", p.take(k), p.take(1));
    println!("{:?} {:?}", p.free, p.used);
    println!("{}", p.give(1));
    println!("{:?} {:?}", p.free, p.used);
    println!("{:?} {:?}", get(&p.free, &5), get(&p.free, &3));
    println!(
        "{:?} {:?}",
        take_it(&mut p.free, 5),
        take_it(&mut p.free, 5)
    );
    let s: BTreeSet<u32> = [10, 20, 30].into();
    let it = s.iter();
    println!("{:?}", it.clone().take(k).collect::<Vec<_>>());
    println!("{:?}", it.clone().rev().take(k).collect::<Vec<_>>());
    println!("{:?}", it.take(k + 1).collect::<Vec<_>>());
    let it = s.iter().copied();
    println!("{:?}", it.take(k).sum::<u32>());
    let mut it = s.iter();
    println!(
        "{:?} {:?}",
        it.next(),
        it.by_ref().take(k).collect::<Vec<_>>()
    );
    println!("{:?}", it.next());
    {
        let mut it = s.clone();
        let key = 20;
        println!("{:?}", it.take(&key));
        println!("{:?}", it);
        for x in [&10, &11] {
            println!("{:?}", it.take(x));
        }
    }
    let mut o = Some(s.clone());
    if let Some(inner) = o.as_mut() {
        println!("{:?}", inner.take(&30));
    }
    println!("{:?}", o.take().map(|x| x.len()));
    println!("{:?}", o);
    let mut sets = vec![s.clone(), BTreeSet::new()];
    println!("{:?} {:?}", sets[0].take(&10), sets[1].take(&10));
    println!("{:?}", sets[0].iter().take(k).collect::<Vec<_>>());
    let mut by: BTreeMap<&str, HashSet<i32>> = BTreeMap::new();
    by.entry("a").or_default().insert(0);
    let zero = 0;
    println!("{:?}", by.get("a").map(|s| s.get(&zero).is_some()));
    println!("{:?}", by.get_mut("a").unwrap().take(&zero));
    println!("{:?}", by["a"].len());
    let f = |x: &u32| s.get(x).copied();
    println!("{:?} {:?}", f(&10), f(&0));
    let found: Vec<u32> = [10, 0, 30]
        .iter()
        .filter_map(|x| s.get(x))
        .cloned()
        .collect();
    println!("{:?}", found);
    let wanted = [30u32, 1];
    let mut rest = s.clone();
    let out: Vec<Option<u32>> = wanted.iter().map(|x| rest.take(x)).collect();
    println!("{:?} {:?}", out, rest);
    let v = vec![4, 5, 6, 7];
    let it = v.iter();
    let n = it.len() - 1;
    println!(
        "{:?} {:?}",
        it.clone().take(n).collect::<Vec<_>>(),
        v.iter().skip(1).take(n).max()
    );
}
