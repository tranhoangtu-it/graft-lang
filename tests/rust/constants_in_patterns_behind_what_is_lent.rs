use std::collections::HashMap;
const ZERO: i32 = 0;
const NAME: &str = "root";
const LIMIT: u8 = 200;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dir {
    N,
    S,
}
const HOME: Dir = Dir::N;

fn main() {
    let mut m: HashMap<&str, i32> = [("a", 0), ("b", i32::MAX), ("c", 3), ("d", 4)]
        .into_iter()
        .collect();
    for k in ["a", "b", "c", "d", "e"] {
        let r1 = match m.get(k) {
            Some(&ZERO) => 1,
            Some(&i32::MAX) => 2,
            Some(3 | 5) => 3,
            Some(_) => 4,
            None => 5,
        };
        let r2 = match m.get(k) {
            Some(0) => 1,
            Some(2147483647) => 2,
            Some(n @ (3 | 5)) => *n + 100,
            Some(_) => 4,
            None => 5,
        };
        let r3 = match m.get_mut(k) {
            Some(&mut ZERO) => 1,
            Some(&mut i32::MAX) => 2,
            Some(3 | 5) => 3,
            Some(n) => {
                *n += 1;
                4
            }
            None => 5,
        };
        let r4 = match m.get_mut(k) {
            Some(0) => 1,
            Some(2147483647) => 2,
            Some(n @ (3 | 5)) => {
                *n = 6;
                7
            }
            Some(_) => 4,
            None => 5,
        };
        println!("{} {} {} {} {}", k, r1, r2, r3, r4);
    }
    println!("{:?} {:?}", m["c"], m["d"]);
    let mut v = vec![0, 0, 7, 0];
    let mut zeros = 0;
    while let Some(0) = v.last() {
        v.pop();
        zeros += 1;
    }
    while let Some(&mut 0) = v.first_mut() {
        v.remove(0);
        zeros += 1;
    }
    println!("{} {:?}", zeros, v);
    let mut a = vec![0, 5];
    let mut b = vec![1, 0];
    if let (Some(0), Some(x)) = (a.get_mut(0), b.get(0)) {
        println!("zero and {}", x);
    }
    match (a.get(1), b.get(1), a.get(9)) {
        (Some(5), Some(0), None) => println!("five zero none"),
        _ => println!("?"),
    }
    match (a.first_mut(), b.last_mut()) {
        (Some(x @ 0), Some(y @ 0)) => {
            *x = 8;
            *y = 9;
        }
        _ => println!("?"),
    }
    println!("{:?} {:?}", a, b);
    let mut rows = vec![vec![0, 1, 2], vec![3], vec![]];
    for i in 0..4 {}
    println!("{:?}", rows);
    let names = vec![NAME.to_string(), "usr".to_string()];
    for i in 0..3 {
        match names.get(i).map(|s| s.as_str()) {
            Some(NAME) => println!("root"),
            Some("usr") => println!("usr"),
            Some(_) => println!("?"),
            None => println!("-"),
        }
    }
    let mut dirs = vec![Dir::N, Dir::S];
    let mut levels = [LIMIT, 1];
    match levels.first_mut() {
        Some(&mut LIMIT) => println!("limit"),
        _ => println!("?"),
    }
    match levels.last_mut() {
        Some(x @ 0..=9) => {
            *x = LIMIT;
        }
        _ => println!("?"),
    }
    match levels.last() {
        Some(200..=255) => println!("high"),
        _ => println!("?"),
    }
    match levels.iter().rposition(|x| *x == 1) {
        None => println!("gone"),
        Some(i) => println!("{}", i),
    }
    let mut n: i32 = 0;
    let r = &mut n;
    match r {
        &mut ZERO => println!("r zero"),
        _ => println!("?"),
    }
    match r {
        x @ 0 => *x = 5,
        _ => {}
    }
    if let 5 = n {
        println!("n five");
    }
    let mut o = Some(Some(0));
    if let Some(Some(0)) = o.as_mut() {
        println!("inner zero");
    }
    if let Some(Some(x)) = o.as_mut() {
        *x = 1;
    }
    if let Some(inner) = o.as_mut() {
        if let Some(1) = inner {
            println!("now one");
        }
        *inner = None;
    }
    println!("{:?}", o);
    let words = ["", "x", "yy"];
    let kinds: Vec<_> = words
        .iter()
        .map(|w| match w.len() {
            0 => "none",
            1 => "one",
            _ => "many",
        })
        .collect();
    println!("{:?}", kinds);
    println!(
        "{:?}",
        words
            .iter()
            .filter(|w| matches!(w.chars().next(), Some('x' | 'y')))
            .count()
    );
    println!(
        "{:?}",
        [Some(0), None, Some(2)]
            .iter()
            .filter(|o| matches!(o, Some(0) | None))
            .count()
    );
    println!(
        "{:?}",
        [(0, 'a'), (1, 'b')]
            .iter()
            .map(|p| match p {
                (0, c) => c.to_ascii_uppercase(),
                (_, 'b') => '!',
                _ => '?',
            })
            .collect::<String>()
    );
}
