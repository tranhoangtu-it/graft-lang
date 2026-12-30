use std::collections::{BTreeSet, HashSet};

fn main() {
    let mut b: BTreeSet<String> = ["pear", "apple", "fig"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    println!("{:?} {:?}", b.get("fig"), b.get("kiwi"));
    println!("{:?} {:?}", b.first(), b.last());
    println!("{:?} {:?}", b.take("pear"), b.take("pear"));
    println!("{} {}", b.remove("apple"), b.remove("apple"));
    println!(
        "{} {}",
        b.insert("date".to_string()),
        b.insert("date".to_string())
    );
    println!("{:?} {:?}", b.iter().nth(0), b.iter().nth(5));
    println!("{:?}", b.iter().take(1).collect::<Vec<_>>());
    b.retain(|s| s.len() == 3);
    println!("{:?}", b);
    let mut h: HashSet<&str> = HashSet::new();
    h.insert("x");
    println!("{:?} {:?}", h.get("x"), h.get("y"));
    println!("{:?} {:?}", h.take("x"), h.take("x"));
    println!("{}", h.len());
    let mut c: BTreeSet<char> = "hello".chars().collect();
    println!("{:?} {:?}", c.get(&'h'), c.get(&'z'));
    println!("{:?}", c.take(&'l'));
    println!("{:?}", c);
    let mut t: BTreeSet<(i32, i32)> = BTreeSet::new();
    t.insert((1, 2));
    t.insert((0, 5));
    println!("{:?} {:?}", t.get(&(1, 2)), t.get(&(9, 9)));
    println!("{:?}", t.take(&(0, 5)));
    println!("{:?}", t);
    let mut u: HashSet<u64> = [7u64].into_iter().collect();
    let key = 7u64;
    println!("{:?}", u.get(&key));
    println!("{:?}", u.take(&key));
    println!("{}", u.len());
    let wanted = vec![1usize, 0];
    let pos: BTreeSet<usize> = [0, 1, 2].into_iter().collect();
    for w in &wanted {
        println!("{:?}", pos.get(w));
    }
    let found: Vec<Option<&usize>> = wanted.iter().map(|w| pos.get(w)).collect();
    println!("{:?}", found);
}
