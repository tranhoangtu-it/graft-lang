use std::cell::RefCell;
use std::collections::*;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum K {
    A(i32),
    B { x: u8, y: Option<bool> },
    C,
}

fn main() {
    let mut m: HashMap<K, Vec<Option<i32>>> = HashMap::new();
    m.insert(K::A(1), vec![Some(0), None, Some(5)]);
    m.insert(
        K::B {
            x: 1,
            y: Some(true),
        },
        vec![],
    );
    m.insert(K::C, vec![None]);
    for k in [
        K::A(1),
        K::B {
            x: 1,
            y: Some(true),
        },
        K::C,
        K::A(2),
    ] {
        let r = match m.get(&k).map(|v| v.as_slice()) {
            Some([Some(0), .., Some(n)]) => format!("zero to {}", n),
            Some([]) => "empty".to_string(),
            Some([None]) => "one none".to_string(),
            Some(_) => "other".to_string(),
            None => "missing".to_string(),
        };
        println!("{}", r);
        if let Some(v) = m.get_mut(&k) {
            for o in v.iter_mut() {
                match o {
                    Some(0) => *o = Some(100),
                    Some(n @ 1..=9) => *n *= 2,
                    Some(_) => {}
                    None => *o = Some(-1),
                }
            }
        }
    }
    println!("{:?} {:?}", m.get(&K::A(1)), m.get(&K::C));
    let keys: BTreeSet<K> = m.keys().cloned().collect();
    for k in &keys {
        match k {
            K::A(1) => println!("a1"),
            K::A(_) => println!("a"),
            K::B { y: Some(true), .. } => println!("b true"),
            K::B { .. } => println!("b"),
            K::C => println!("c"),
        }
    }
    match keys.first() {
        Some(K::A(1)) => println!("first a1"),
        _ => println!("?"),
    }
    match keys.iter().last() {
        Some(K::C) => println!("last c"),
        _ => println!("?"),
    }
    let shared = Rc::new(RefCell::new(vec![0, 3]));
    match shared.borrow().first() {
        Some(0) => println!("shared zero"),
        _ => println!("?"),
    }
    match shared.borrow_mut().get_mut(1) {
        Some(3) => println!("shared three"),
        _ => println!("?"),
    }
    if let Some(x) = shared.borrow_mut().last_mut() {
        *x += 1;
    }
    if let Some(4) = shared.borrow().last() {
        println!("now four");
    }
    println!("{:?}", shared.borrow().get(5).is_none());
    let bytes = b"a0-";
    for i in 0..4 {
        match bytes.get(i) {
            Some(b'a'..=b'z') => print!("letter "),
            Some(b'0') => print!("zero "),
            Some(b'-' | b'+') => print!("sign "),
            Some(_) => print!("? "),
            None => println!("end"),
        }
    }
    let mut grid = vec![vec!['.'; 2]; 2];
    grid[1][0] = '#';
    for (r, c) in [(0, 0), (1, 0), (1, 5), (9, 0)] {
        match grid.get(r).and_then(|row| row.get(c)) {
            Some('#') => print!("wall "),
            Some('.') => print!("free "),
            Some(_) => print!("? "),
            None => print!("out "),
        }
        match grid.get_mut(r).and_then(|row| row.get_mut(c)) {
            Some(x @ '#') => {
                *x = 'o';
                print!("open ")
            }
            Some(_) => print!("same "),
            None => print!("out "),
        }
    }
    println!("{:?}", grid);
    let t = (0, Some("x"), [1, 2]);
    match &t {
        (0, Some("x"), [1, _]) => println!("all"),
        _ => println!("?"),
    }
    match t {
        (0, Some(s), [_, b]) if b > 1 => println!("{} {}", s, b),
        _ => println!("?"),
    }
    let floats = [0.0, 1.5];
    match floats.first() {
        Some(x) if *x == 0.0 => println!("zero"),
        _ => println!("?"),
    }
    let big: Vec<u64> = vec![u64::MAX, 0];
    match big.first() {
        Some(&u64::MAX) => println!("max"),
        Some(0) => println!("0"),
        _ => println!("?"),
    }
    match big.last() {
        Some(&u64::MAX) => println!("max"),
        Some(0) => println!("0"),
        _ => println!("?"),
    }
    let neg: Vec<i8> = vec![-128, 127, -1];
    for i in 0..3 {
        match neg.get(i) {
            Some(-128) => println!("least"),
            Some(127) => println!("most"),
            Some(-1) => println!("minus"),
            _ => println!("?"),
        }
    }
    let mut neg = neg;
    for i in 0..3 {
        match neg.get_mut(i) {
            Some(-128) => println!("least"),
            Some(127) => println!("most"),
            Some(x @ -5..=-1) => {
                *x = 3;
                println!("set")
            }
            _ => println!("?"),
        }
    }
    println!("{:?}", neg);
    let s = String::from("hey");
    match s.chars().nth(0) {
        Some('h') => println!("h"),
        _ => println!("?"),
    }
    match s.chars().rev().next() {
        Some('y') => println!("y"),
        _ => println!("?"),
    }
    match s.get(0..1) {
        Some("h") => println!("h"),
        _ => println!("?"),
    }
    match s.split('e').next() {
        Some("h") => println!("h"),
        _ => println!("?"),
    }
    match s.strip_prefix("he") {
        Some("y") => println!("y"),
        _ => println!("?"),
    }
    match s.find('e') {
        Some(0) => println!("0"),
        Some(1) => println!("1"),
        _ => println!("?"),
    }
    match s.split_once('e') {
        Some(("h", "y")) => println!("h y"),
        _ => println!("?"),
    }
    match s.char_indices().nth(2) {
        Some((2, 'y')) => println!("2y"),
        _ => println!("?"),
    }
    match s.parse::<i32>() {
        Ok(0) => println!("0"),
        Ok(_) => println!("n"),
        Err(_) => println!("err"),
    }
}
