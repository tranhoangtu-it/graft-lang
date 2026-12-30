use std::collections::{BTreeMap, HashMap};

fn main() {
    let mut m: HashMap<&str, i32> = HashMap::new();
    m.insert("a", 0);
    m.insert("b", -1);
    m.insert("c", 3);
    m.insert("d", 9);
    for k in ["a", "b", "c", "d", "e"] {
        let t = match m.get(k) {
            Some(0) => "zero".to_string(),
            Some(&-1) => "minus one".to_string(),
            Some(1..=5) => "small".to_string(),
            Some(n) => format!("big {}", n),
            None => "none".to_string(),
        };
        let u = match m.get_mut(k) {
            Some(0) => "zero".to_string(),
            Some(-1) => "minus one".to_string(),
            Some(1..=5) => "small".to_string(),
            Some(n) => {
                *n += 1;
                format!("big {}", n)
            }
            None => "none".to_string(),
        };
        println!("{} {} {}", k, t, u);
    }
    let mut v = vec![0, 7, 2];
    if let Some(0) = v.first() {
        println!("first zero");
    }
    if let Some(0) = v.first_mut() {
        println!("first_mut zero");
    }
    if let Some(2) = v.last() {
        println!("last two");
    }
    if let Some(2) = v.last_mut() {
        println!("last_mut two");
    }
    if let Some(7) = v.get(1) {
        println!("get seven");
    }
    if let Some(7) = v.get_mut(1) {
        println!("get_mut seven");
    }
    if let Some(&7) = v.get(1) {
        println!("get &seven");
    }
    if let Some(0) = v.iter().next() {
        println!("iter zero");
    }
    if let Some(0) = v.iter_mut().next() {
        println!("iter_mut zero");
    }
    if let Some(7) = v.iter().find(|x| **x > 5) {
        println!("find seven");
    }
    if let Some(2) = v.iter().max_by_key(|x| (**x as i32 - 2).abs() * -1) {
        println!("closest two");
    }
    println!("{}", matches!(v.get(0), Some(0)));
    println!("{}", matches!(v.get_mut(0), Some(0)));
    println!("{}", matches!(v.get_mut(1), Some(0)));
    println!("{}", matches!(v.last_mut(), Some(1..=3)));
    let mut b: BTreeMap<i32, char> = BTreeMap::new();
    b.insert(1, 'a');
    b.insert(2, 'z');
    match b.get_mut(&1) {
        Some('a') => println!("a!"),
        Some(c) => println!("other {}", c),
        None => println!("none"),
    }
    match b.get_mut(&2) {
        Some('a') => println!("a!"),
        Some(c) => println!("other {}", c),
        None => println!("none"),
    }
    match b.get(&2) {
        Some('a'..='m') => println!("first half"),
        Some(_) => println!("second half"),
        None => println!("none"),
    }
    match b.first_key_value() {
        Some((1, 'a')) => println!("one a"),
        _ => println!("else"),
    }
    match b.last_key_value() {
        Some((2, c)) => println!("two {}", c),
        _ => println!("else"),
    }
}
