use std::collections::HashMap;
use std::ops::{Range, RangeInclusive};

fn as_written() {
    println!("{:?} {:?} {:?}", 1..=3, 1..4, 5..2);
    println!("{:?} {:?} {:?} {:?}", 5..=4, 5..=2, 5..5, 5..=5);
    let r = 2..=5;
    println!("{:?} {}", r, r.contains(&5));
    let e = 9..3;
    println!("{:?} {} {}", e, e.is_empty(), e.len());
}

fn size(r: std::ops::Range<usize>) -> usize {
    r.end - r.start
}
fn fields() {
    println!("{}", size(2..9));
    let r = 1..5;
    println!("{} {} {}", r.start, r.end, r.end - r.start);
}

fn inside(a: &RangeInclusive<u32>, b: &RangeInclusive<u32>) -> bool {
    a.start() <= b.start() && a.end() >= b.end()
}
fn functions() {
    println!("{}", inside(&(2..=9), &(3..=4)));
    let r = 1..=5;
    println!("{} {} {}", r.start(), r.end(), r.contains(&3));
    let (a, b) = r.into_inner();
    println!("{} {}", a, b);
}

fn in_lists() {
    let v: Vec<Range<usize>> = vec![0..3, 5..8];
    for r in &v {
        println!("{:?} {}", r, r.len());
    }
    let n: usize = v.iter().map(|r| r.end - r.start).sum();
    println!("{} {:?}", n, v);
    let w: Vec<RangeInclusive<i32>> = vec![1..=2, 3..=4];
    println!("{:?}", w);
    println!("{:?}", [1..2, 3..4]);
}

fn in_other_values() {
    let r = (1..=3, "x");
    println!("{:?}", r);
    println!("{:?} {:?}", Some(1..=3), Some(1..3));
    let o: Option<std::ops::RangeInclusive<u8>> = None;
    println!("{:?}", o);
}

fn compared() {
    println!("{}", (1..4) == (1..4));
    println!("{} {}", (1..=3) == (1..=3), (1..=3) == (1..=4));
    println!("{}", (5..2) == (5..3));
    let a = 1u8..=255;
    println!("{:?} {} {}", a, a.contains(&7), a.clone().count());
}

fn used_as_before() {
    let r = 3..7;
    match 5 {
        x if r.contains(&x) => println!("in {:?}", r),
        _ => println!("out"),
    }
    println!("{:?} {:?}", (3..7).min(), (3..=7).max());
    println!("{:#?} {:#?}", 1..3, 1..=3);
    let lo = 5;
    let hi = 9;
    let s = lo..hi;
    println!("{:?} {:?}", s, lo..=hi);
    let v: Vec<i32> = s.collect();
    println!("{:?}", v);
}

fn pick(b: bool) -> std::ops::Range<i32> {
    if b {
        0..5
    } else {
        5..1
    }
}
fn from_a_function() {
    println!("{:?} {:?}", pick(true), pick(false));
    let c = pick(true).contains(&4);
    println!("{}", c);
    for i in pick(true) {
        print!("{} ", i);
    }
    println!();
    let mut t = 0;
    for i in pick(true).rev() {
        t = t * 10 + i;
    }
    println!("{}", t);
}

fn at_the_limits() {
    let r = -3..=3i64;
    println!("{:?} {}", r, r.clone().map(|x| x * x).sum::<i64>());
    println!("{:?}", i64::MIN..=i64::MAX);
    println!("{}", (i64::MIN..=i64::MAX).contains(&5));
    println!("{:?} {}", 0..u64::MAX, (0..u64::MAX).contains(&5));
    println!("{:?}", 0..=u64::MAX);
    let f = i32::MIN..=i32::MAX;
    println!("{:?} {}", f, f.contains(&-7));
}

fn of_characters() {
    let r = 'a'..='e';
    println!("{:?} {} {}", r, r.contains(&'c'), r.contains(&'z'));
    println!("{} {}", r.start(), r.end());
    let s: String = r.clone().rev().collect();
    println!("{} {}", s, r.count());
    println!("{:?}", 'x'..'z');
}

fn characters_one_by_one() {
    for c in 'a'..='e' {
        print!("{}", c);
    }
    let v: Vec<char> = ('a'..'e').collect();
    println!("{:?}", v);
    let w: String = ('a'..='c').chain('0'..='2').collect();
    println!("{}", w);
    println!("{:?}", ('a'..='c').zip(1..).collect::<Vec<_>>());
    println!("{:?}", ('a'..='z').nth(3));
    for (i, c) in ('a'..='c').enumerate() {
        print!("{}{} ", i, c);
    }
    println!("{}", ('a'..='z').filter(|c| "aeiou".contains(*c)).count());
    println!(
        "{:?}",
        ('a'..='c')
            .map(|c| c.to_ascii_uppercase())
            .collect::<String>()
    );
}

fn in_a_map() {
    let mut rules: HashMap<String, Vec<RangeInclusive<u32>>> = HashMap::new();
    rules.insert("row".into(), vec![1..=3, 5..=7]);
    let ok = rules.values().any(|v| v.iter().any(|r| r.contains(&6)));
    println!("{} {:?}", ok, rules);
}

fn stepped_and_turned() {
    let r = 2..=8;
    let n = r.end() - r.start() + 1;
    println!("{}", n);
    println!("{:?}", r.clone().step_by(3).collect::<Vec<_>>());
    println!("{:?}", r.clone().rev().take(2).collect::<Vec<_>>());
    let e = 4..=3;
    println!("{} {}", e.is_empty(), e.clone().count());
    println!("{:>8} {:<8}|", format!("{:?}", r), format!("{:?}", 1..2));
}

#[derive(Debug)]
enum E {
    A(std::ops::Range<i32>),
    B { r: std::ops::RangeInclusive<i32> },
}
fn in_variants() {
    println!("{:?} {:?}", E::A(1..2), E::B { r: 1..=2 });
    println!("{:#?}", E::B { r: 1..=2 });
    match E::A(3..9) {
        E::A(r) if r.len() > 3 => println!("{:?} {}", r, r.start),
        _ => {}
    }
}

fn main() {
    as_written();
    fields();
    functions();
    in_lists();
    in_other_values();
    compared();
    used_as_before();
    from_a_function();
    at_the_limits();
    of_characters();
    characters_one_by_one();
    in_a_map();
    stepped_and_turned();
    in_variants();
}
