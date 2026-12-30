use std::cmp::Ordering;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
struct P {
    name: String,
    age: u32,
    tags: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Low,
    High(u8),
}

fn main() {
    let mut calls = 0;
    let mut v: Vec<i32> = (0..50).map(|x| (x * 37) % 41).collect();
    v.sort_by_cached_key(|x| {
        calls += 1;
        x % 7
    });
    println!("{} {:?}", calls, v);
    let mut people = vec![
        P {
            name: "Cy".into(),
            age: 30,
            tags: vec!["x".into()],
        },
        P {
            name: "Al".into(),
            age: 25,
            tags: vec![],
        },
        P {
            name: "Bo".into(),
            age: 30,
            tags: vec!["y".into(), "z".into()],
        },
        P {
            name: "di".into(),
            age: 25,
            tags: vec!["w".into()],
        },
    ];
    people.sort_by_cached_key(|p| {
        println!("key of {}", p.name);
        (std::cmp::Reverse(p.age), p.name.to_lowercase())
    });
    for p in &people {
        println!("{} {} {:?}", p.name, p.age, p.tags);
    }
    people.sort_by_cached_key(|p| p.name.to_uppercase());
    println!(
        "{:?}",
        people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>()
    );
    people[1..].sort_by_cached_key(|p| p.tags.len());
    println!(
        "{:?}",
        people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>()
    );
    let mut words = vec![
        "pear".to_string(),
        "fig".to_string(),
        "banana".to_string(),
        "kiwi".to_string(),
    ];
    words.sort_by_cached_key(String::len);
    println!("{:?}", words);
    words.sort_by_cached_key(|w| w.chars().rev().collect::<String>());
    println!("{:?}", words);
    let mut r = vec![Rank::High(3), Rank::Low, Rank::High(1)];
    r.sort_by_cached_key(|x| *x);
    println!("{:?}", r);
    let mut arr = [(3, 'c'), (1, 'a'), (2, 'b'), (1, 'z')];
    arr.sort_by_cached_key(|p| p.0);
    println!("{:?}", arr);
    let mut comparisons = 0;
    let mut n: Vec<i32> = (0..20).map(|x| (x * 7) % 20).collect();
    n.sort_by(|a, b| {
        comparisons += 1;
        a.cmp(b)
    });
    println!("{} {:?}", comparisons, n);
    let mut keys = 0;
    let mut n: Vec<i32> = (0..15).map(|x| (x * 11) % 15).collect();
    n.sort_by_key(|x| {
        keys += 1;
        -x
    });
    println!("{} {:?}", keys, n);
    let mut keys = 0;
    let mut n: Vec<i32> = (0..12).map(|x| (x * 5) % 12).collect();
    n.sort_unstable_by_key(|x| {
        keys += 1;
        *x
    });
    println!("{} {:?}", keys, n);
    let same = [1, 2, 2, 2, 2, 3, 3, 5, 8, 8, 8];
    for x in 0..10 {
        print!("{:?} ", same.binary_search(&x));
    }
    println!();
    for x in 0..10 {
        print!("{:?} ", same.binary_search_by(|p| p.cmp(&x)));
    }
    println!();
    for x in 0..10 {
        print!("{:?} ", same.binary_search_by_key(&(x * 2), |p| p * 2));
    }
    println!();
    for x in 0..10 {
        print!("{} ", same.partition_point(|p| *p < x));
    }
    println!();
    let floats: [f64; 4] = [0.5, 1.5, 1.5, 2.5];
    println!(
        "{:?} {:?}",
        floats.binary_search_by(|p| p.partial_cmp(&1.5).unwrap()),
        floats.binary_search_by(|p| p.total_cmp(&9.0))
    );
    let names = ["ann", "bob", "bob", "cy"];
    println!(
        "{:?} {:?} {:?}",
        names.binary_search(&"bob"),
        names.binary_search(&"b"),
        names.binary_search(&"zed")
    );
    let owned: Vec<String> = names.iter().map(|s| s.to_string()).collect();
    println!(
        "{:?} {:?}",
        owned.binary_search(&"bob".to_string()),
        owned.binary_search_by(|s| s.as_str().cmp("cy"))
    );
    let pairs = [(1, "a"), (2, "b"), (4, "d")];
    println!(
        "{:?} {:?}",
        pairs.binary_search_by_key(&2, |&(k, _)| k),
        pairs.binary_search_by_key(&3, |p| p.0)
    );
    let empty: Vec<i32> = vec![];
    println!(
        "{:?} {}",
        empty.binary_search(&1),
        empty.partition_point(|x| *x < 1)
    );
    let ranks = [Rank::Low, Rank::High(1), Rank::High(7)];
    println!(
        "{:?} {:?}",
        ranks.binary_search(&Rank::High(7)),
        ranks.binary_search(&Rank::High(2))
    );
    let mut asked = Vec::new();
    let at = same.binary_search_by(|p| {
        asked.push(*p);
        if *p < 3 {
            Ordering::Less
        } else if *p > 3 {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    });
    println!("{:?} {:?}", at, asked);
    let mut d = vec![10, 11, 20, 21, 22, 30];
    let mut order = Vec::new();
    d.dedup_by_key(|x| {
        order.push(*x);
        *x / 10
    });
    println!("{:?} {:?}", d, order);
    let mut m: BTreeMap<i32, i32> = BTreeMap::new();
    for x in &v {
        *m.entry(x % 3).or_insert(0) += 1;
    }
    println!("{:?}", m);
}
