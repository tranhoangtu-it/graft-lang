use std::collections::{BTreeMap, BinaryHeap, HashMap};

/// Three words, each with a list.
fn b() -> BTreeMap<String, Vec<u32>> {
    let mut m = BTreeMap::new();
    m.insert("a".to_string(), vec![1, 2]);
    m.insert("b".to_string(), vec![3]);
    m.insert("c".to_string(), vec![]);
    m
}

/// Three numbers, each with a pair.
fn n() -> BTreeMap<u32, (u32, u32)> {
    let mut m = BTreeMap::new();
    m.insert(10, (1, 2));
    m.insert(20, (3, 4));
    m.insert(30, (5, 6));
    m
}

fn looked_at() {
    for kv in n().iter() {
        println!("{:?} {} {:?}", kv, kv.0, kv.1);
    }
    let m = n();
    for kv in &m {
        println!("{:?} {}", kv, (kv.1).0);
    }
}

fn with_lists() {
    let m = b();
    for kv in &m {
        println!("{:?} {} {}", kv, kv.0, kv.1.len());
        let (k, v) = kv;
        println!("{} {:?}", k, v);
    }
    println!("{}", m.len());
}

fn taken_over() {
    let m = b();
    let mut all = Vec::new();
    for kv in m {
        all.push(kv);
    }
    println!("{:?}", all);
}

fn with_its_position() {
    let m = b();
    for (i, kv) in m.iter().enumerate() {
        println!("{} {:?} {}", i, kv, kv.0);
    }
    for (i, kv) in m.into_iter().enumerate() {
        println!("{} {:?}", i, kv);
        let (k, v) = kv;
        println!("{}{}", k, v.len());
    }
}

fn with_a_map_inside() {
    let mut m: BTreeMap<String, BTreeMap<String, u32>> = BTreeMap::new();
    m.entry("x".into()).or_default().insert("p".into(), 1);
    m.entry("x".into()).or_default().insert("q".into(), 2);
    m.entry("y".into()).or_default().insert("r".into(), 3);
    for (i, kv) in m.iter().enumerate() {
        println!("{} {} {:?}", i, kv.0, kv.1.get("q"));
        println!("{:?}", kv);
    }
    for (_, inner) in m.iter_mut() {
        for (i, (_, v)) in inner.iter_mut().enumerate() {
            *v += 10 * i as u32;
        }
    }
    println!("{:?}", m);
}

fn kept_for_later() {
    let m = b();
    let mut last = None;
    for kv in &m {
        last = Some(kv);
    }
    println!("{:?}", last);
    let mut keys = vec![];
    for kv in &m {
        keys.push(kv.0);
    }
    println!("{:?}", keys);
    for kv in &m {
        if kv.1.is_empty() {
            println!("empty {}", kv.0);
        }
    }
    let c = m.iter().fold(0, |a, kv| a + kv.1.len());
    println!("{}", c);
}

fn f(e: (&u32, &(u32, u32))) -> u32 {
    *e.0 + (e.1).1
}
fn handed_on() {
    let m = n();
    for e in m.iter() {
        println!("{}", f(e));
    }
    for (i, e) in m.iter().enumerate() {
        println!("{} {}", i, f(e));
    }
    for e in &m {
        let t = e;
        println!("{:?} {}", t, *t.0 + 1);
    }
}

fn small_values() {
    let m: BTreeMap<u8, i64> = (1..=4).map(|x| (x, x as i64 * x as i64)).collect();
    for kv in &m {
        print!("{}:{} ", kv.0, kv.1);
    }
    println!();
    for (i, (k, v)) in m.iter().enumerate() {
        print!("{}", i as i64 + *k as i64 + v);
    }
    println!();
    let m2: BTreeMap<char, f64> = [('a', 1.5), ('b', 2.5)].into_iter().collect();
    for kv in &m2 {
        println!("{:?}", kv);
    }
    let e: BTreeMap<u8, u8> = BTreeMap::new();
    for (i, kv) in e.iter().enumerate() {
        println!("{} {:?}", i, kv);
    }
    println!("done");
}

fn main() {
    looked_at();
    with_lists();
    taken_over();
    with_its_position();
    with_a_map_inside();
    kept_for_later();
    handed_on();
    small_values();
}
