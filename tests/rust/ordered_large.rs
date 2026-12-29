use std::collections::{BTreeMap, BTreeSet};

fn next(x: &mut u64) -> u64 {
    *x ^= *x << 13;
    *x ^= *x >> 7;
    *x ^= *x << 17;
    *x
}

fn main() {
    let mut x: u64 = 88172645463325252;
    // Entries come and go, in any order.
    let mut m: BTreeMap<i64, String> = BTreeMap::new();
    let mut sum: i64 = 0;
    for i in 0..40000 {
        let key = (next(&mut x) % 6000) as i64;
        match next(&mut x) % 8 {
            0 | 1 | 2 => {
                if let Some(old) = m.insert(key, format!("v{i}")) { sum += old.len() as i64; }
            }
            3 => { if let Some(old) = m.remove(&key) { sum += old.len() as i64 * 3; } }
            4 => { if let Some((k, _)) = m.range(key..).next() { sum += *k; } }
            5 => { if let Some((k, v)) = m.range(..key).next_back() { sum += *k * v.len() as i64; } }
            6 => {
                if let Some(k) = m.keys().next() { sum += *k; }
                if let Some(k) = m.keys().next_back() { sum -= *k; }
                if let Some(v) = m.values().next() { sum += v.len() as i64; }
            }
            _ => { m.entry(key).or_insert_with(String::new).push('x'); }
        }
        if i % 9000 == 17 { println!("{} {} {:?} {:?}", m.len(), sum, m.first_key_value(), m.last_key_value()); }
    }
    let mut text = 0;
    let mut before = -1;
    for (k, v) in &m { assert!(*k > before); before = *k; text += v.len() as i64 * (*k % 7); }
    println!("{} {} {}", m.len(), text, before);
    for (_, v) in m.iter_mut() { v.push('!'); }
    println!("{}", m.values().map(|v| v.len()).sum::<usize>());
    println!("{:?}", m.range(1000..1020).collect::<Vec<_>>());
    println!("{:?}", m.range(5990..=5999).map(|(k, _)| *k).collect::<Vec<_>>());
    println!("{:?}", m.iter().rev().take(3).collect::<Vec<_>>());
    let mut seen = 0;
    for (k, _) in &m { if *k > 700 { break; } if *k % 2 == 0 { continue; } seen += 1; }
    println!("{seen}");
    let same = m.clone();
    println!("{}", same == m);
    m.retain(|k, _| k % 3 == 0);
    println!("{} {} {}", m.len(), same == m, m < same);
    while m.len() > 400 { m.pop_first(); m.pop_last(); }
    println!("{} {:?} {:?}", m.len(), m.keys().next(), m.keys().last());
    // Lists as values, changed where they lie.
    let mut lists: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for i in 0..5000 { lists.entry(format!("k{}", i * 7919 % 1009)).or_default().push(i); }
    if let Some(l) = lists.get_mut("k5") { l.clear(); l.push(1); }
    println!("{} {:?} {:?}", lists.len(), lists["k5"], lists["k1000"]);
    println!("{:?}", lists.iter().next());
    // Pairs in a set, as in a queue of events.
    let mut s: BTreeSet<(i64, i64)> = BTreeSet::new();
    for i in 0..3000 { s.insert(((next(&mut x) % 500) as i64, i)); }
    let mut out = 0;
    for i in 0..5000 {
        if let Some(&(t, id)) = s.iter().next() {
            out = (out * 31 + t * 7 + id) % 1000003;
            s.remove(&(t, id));
            if i % 3 != 0 { s.insert((t + (next(&mut x) % 90) as i64, id)); }
        }
    }
    println!("{} {} {:?} {:?}", s.len(), out, s.first(), s.last());
    println!("{:?} {:?}", s.range((600, 0)..).next(), s.range(..(600, 0)).next_back());
    let low: BTreeSet<(i64, i64)> = s.iter().filter(|p| p.0 < 620).cloned().collect();
    println!("{} {} {}", low.len(), s.difference(&low).count(), low.is_subset(&s));
    let mut up: BTreeSet<i64> = BTreeSet::new();
    for i in 0..2000 { up.insert(i); }
    for i in (0..2000).rev() { up.insert(-i); }
    println!("{} {:?} {:?}", up.len(), up.first(), up.iter().skip(1998).take(3).collect::<Vec<_>>());
    while let Some(v) = up.pop_last() { if v == 3 { break; } }
    println!("{} {}", up.len(), up.iter().sum::<i64>());
    up.clear();
    println!("{:?} {:?}", up.is_empty(), up.iter().next());
}
