use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

fn main() {
    let mut b: BTreeSet<i32> = [1, 2, 3, 4, 5, 6].into_iter().collect();
    let tail = b.split_off(&4);
    println!("{:?} {:?}", b, tail);
    println!("{:?} {:?}", b.replace(2), b.replace(9));
    println!("{:?}", b);
    let c: BTreeSet<i32> = [2, 3, 8].into_iter().collect();
    println!(
        "{:?} {:?}",
        b.intersection(&c).collect::<Vec<_>>(),
        b.union(&c).count()
    );
    println!(
        "{} {} {}",
        b.is_subset(&c),
        b.is_disjoint(&tail),
        b.is_superset(&c)
    );
    b.clear();
    println!("{:?} {}", b.first(), b.is_empty());
    println!("{:?}", b.pop_last());
    let mut h: HashSet<i32> = [4].into_iter().collect();
    let all: Vec<i32> = h.drain().collect();
    println!("{:?} {}", all, h.len());
    let mut m: BTreeMap<i32, String> = (1..=5).map(|i| (i, format!("v{}", i))).collect();
    let high = m.split_off(&3);
    println!("{:?} {:?}", m, high);
    println!("{:?} {:?}", m.get_key_value(&1), m.get_key_value(&7));
    println!("{:?} {:?}", m.remove_entry(&1), m.remove_entry(&7));
    println!("{:?}", high.range(4..).next());
    println!("{:?}", high.range(..=4).next_back());
    println!("{:?} {:?}", high.keys().next(), high.values().last());
    println!("{:?}", high.iter().rev().nth(0));
    let mut hm: HashMap<u8, u8> = HashMap::new();
    hm.insert(1, 2);
    let list: Vec<(u8, u8)> = hm.drain().collect();
    println!("{:?} {}", list, hm.is_empty());
    let mut first = high.clone();
    println!("{:?}", first.pop_first());
    println!(
        "{:?} {:?}",
        high.iter().position(|(k, _)| *k == 4),
        high.contains_key(&4)
    );
}
