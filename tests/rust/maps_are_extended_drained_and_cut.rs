// What maps have beside `insert` and `get`: more entries at once, all of them taken out, parts from
// one key to another, and the first and the last entry.
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::ops::Bound;
use std::ops::Bound::Excluded;
use std::ops::Bound::Included;
use std::ops::Bound::Unbounded;

fn case_remove_entry() {
    let mut m = HashMap::from([("a", 1), ("b", 2)]);
    println!("{:?} {:?}", m.remove_entry("a"), m.remove_entry("z"));
    println!("{:?}", m.get_key_value("b"));
}

fn case_remove_entry_btree() {
    let mut m = BTreeMap::from([("a", 1), ("b", 2)]);
    println!("{:?} {:?}", m.remove_entry("a"), m.remove_entry("z"));
    println!("{:?} {:?}", m.get_key_value("b"), m);
}

fn case_extend_pairs() {
    let mut m = HashMap::from([("a", 1)]);
    m.extend([("b", 2), ("a", 3)]);
    println!("{} {} {}", m["a"], m["b"], m.len());
    m.extend(vec![("c", 4)]);
    m.extend(HashMap::from([("d", 5)]));
    println!("{}", m.len());
}

fn case_extend_btree() {
    let mut m = BTreeMap::from([(1, 'a')]);
    m.extend([(3, 'c'), (2, 'b')]);
    println!("{:?}", m);
    m.extend((5..7).map(|i| (i, 'z')));
    println!("{:?}", m);
    m.extend(m.clone());
    println!("{:?}", m);
}

fn case_extend_iter_map() {
    let mut m = BTreeMap::new();
    let ws = vec!["aa", "b"];
    m.extend(ws.iter().map(|w| (w.to_string(), w.len())));
    println!("{:?}", m);
}

fn case_extend_refs() {
    let mut m = BTreeMap::from([(1, 2)]);
    let o = BTreeMap::from([(3, 4)]);
    m.extend(&o);
    println!("{:?} {:?}", m, o);
}

fn case_drain() {
    let mut m = HashMap::from([(1, 2), (3, 4)]);
    let mut v: Vec<(i32, i32)> = m.drain().collect();
    v.sort();
    println!("{:?} {}", v, m.len());
    for (k, v) in m.drain() {
        println!("{} {}", k, v);
    }
}

fn case_drain_for() {
    let mut m = HashMap::from([("a".to_string(), 2)]);
    for (k, v) in m.drain() {
        println!("{} {}", k, v);
    }
    println!("{:?}", m);
    m.insert("b".into(), 3);
    println!("{:?}", m);
}

fn case_pop_first_last() {
    let mut m = BTreeMap::from([(1, 'a'), (2, 'b'), (3, 'c')]);
    println!("{:?} {:?} {:?}", m.pop_first(), m.pop_last(), m);
    m.clear();
    println!("{:?} {:?}", m.pop_first(), m.pop_last());
}

fn case_first_last_kv() {
    let m = BTreeMap::from([(1, 'a'), (2, 'b')]);
    println!("{:?} {:?}", m.first_key_value(), m.last_key_value());
    if let Some((k, v)) = m.first_key_value() {
        println!("{} {}", k, v);
    }
}

fn case_range_bounds_pair() {
    let m: BTreeMap<i32, i32> = (1..=10).map(|i| (i, i * i)).collect();
    for (k, v) in m.range((Excluded(3), Included(6))) {
        println!("{} {}", k, v);
    }
    println!("{:?}", m.range((Excluded(8), Unbounded)).next());
    println!("{:?}", m.range((Unbounded, Excluded(3))).next_back());
}

fn case_range_bounds_bound() {
    let m: BTreeMap<i32, i32> = (1..=10).map(|i| (i, i * i)).collect();
    let v: Vec<_> = m.range((Bound::Included(3), Bound::Excluded(5))).collect();
    println!("{:?}", v);
}

fn case_range_forms() {
    let m: BTreeMap<i32, i32> = (1..=10).map(|i| (i, i * i)).collect();
    println!("{:?}", m.range(..=3).next_back());
    println!("{:?}", m.range(4..).next());
    println!("{}", m.range(3..6).count());
    println!("{:?}", m.range(..).map(|(k, _)| *k).collect::<Vec<_>>());
    println!("{:?}", m.range(20..).next());
}

fn case_range_mut() {
    let mut m: BTreeMap<i32, i32> = (1..=5).map(|i| (i, i)).collect();
    for (_, v) in m.range_mut(2..4) {
        *v *= 10;
    }
    println!("{:?}", m);
}

fn case_range_rev() {
    let m: BTreeMap<i32, i32> = (1..=5).map(|i| (i, i)).collect();
    for (k, v) in m.range(2..=4).rev() {
        println!("{} {}", k, v);
    }
}

fn case_split_off_map() {
    let mut m: BTreeMap<i32, i32> = (1..=5).map(|i| (i, i)).collect();
    let b = m.split_off(&3);
    println!("{:?} {:?}", m, b);
    let c = m.split_off(&9);
    println!("{:?} {:?}", m, c);
}

fn case_append_map() {
    let mut a = BTreeMap::from([(1, 'a'), (2, 'b')]);
    let mut b = BTreeMap::from([(2, 'x'), (3, 'c')]);
    a.append(&mut b);
    println!("{:?} {:?}", a, b);
}

fn case_retain_map() {
    let mut a = BTreeMap::from([(1, 5), (2, 6)]);
    a.retain(|k, v| {
        *v += 1;
        *k > 1
    });
    println!("{:?}", a);
    let mut h = HashMap::from([(1, 5), (2, 6)]);
    h.retain(|_, v| *v > 5);
    println!("{:?}", h);
}

fn case_iter_nth() {
    let a = BTreeMap::from([(1, 5), (2, 6)]);
    println!("{:?} {:?}", a.iter().nth(1), a.iter().nth(2));
    println!("{:?}", a.keys().nth(1));
    println!("{:?}", a.values().nth(0));
    println!("{:?}", a.iter().skip(1).next());
}

fn case_into_keys_values() {
    let a = BTreeMap::from([("a", 5), ("b", 6)]);
    let k: Vec<&str> = a.clone().into_keys().collect();
    let v: Vec<i32> = a.into_values().collect();
    println!("{:?} {:?}", k, v);
    let h = HashMap::from([(1, 2)]);
    println!("{:?}", h.into_values().sum::<i32>());
}

fn case_iter_rev() {
    let a = BTreeMap::from([("a", 5), ("b", 6)]);
    for (k, v) in a.iter().rev() {
        println!("{} {}", k, v);
    }
    println!("{:?} {:?}", a.keys().rev().next(), a.keys().next_back());
    println!("{:?}", a.iter().next_back());
}

fn case_range_string_keys() {
    let m: BTreeMap<String, i32> = [("apple", 1), ("bob", 2), ("cat", 3)]
        .iter()
        .map(|(a, b)| (a.to_string(), *b))
        .collect();
    for (k, v) in m.range("b".to_string()..) {
        println!("{} {}", k, v);
    }
    for (k, _) in m.range("apple".to_string().."c".to_string()) {
        println!("{}", k);
    }
}

fn main() {
    case_remove_entry();
    case_remove_entry_btree();
    case_extend_pairs();
    case_extend_btree();
    case_extend_iter_map();
    case_extend_refs();
    case_drain();
    case_drain_for();
    case_pop_first_last();
    case_first_last_kv();
    case_range_bounds_pair();
    case_range_bounds_bound();
    case_range_forms();
    case_range_mut();
    case_range_rev();
    case_split_off_map();
    case_append_map();
    case_retain_map();
    case_iter_nth();
    case_into_keys_values();
    case_iter_rev();
    case_range_string_keys();
}
