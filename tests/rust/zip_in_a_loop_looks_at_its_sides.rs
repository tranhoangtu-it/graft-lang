use std::collections::*;
fn main() {
    let v = vec![1i64, 2, 3, 4, 5, 6];
    let w = vec![7i64, 8];
    let two = vec![1i64, 2];
    let t: Vec<String> = v.iter().map(|x| x.to_string()).collect();
    let d: VecDeque<i64> = v.iter().copied().collect();
    let m: BTreeMap<i64, i64> = v.iter().map(|x| (*x, *x)).collect();
    let mut n = 0;
    for (_, b) in v.iter().skip(1).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("29 {n}");
    n = 0;
    for (_, b) in v.iter().take(5).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("30 {n}");
    n = 0;
    for (_, b) in v.iter().rev().map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("31 {n}");
    n = 0;
    for (_, b) in v.iter().step_by(1).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("32 {n}");
    n = 0;
    for (_, b) in v.iter().step_by(2).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("33 {n}");
    n = 0;
    for (_, b) in v.iter().chain(w.iter()).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("34 {n}");
    n = 0;
    for (_, b) in (1..=6i64).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("35 {n}");
    n = 0;
    for (_, b) in v.iter().map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("36 {n}");
    n = 0;
    for (_, b) in t.iter().map(|x| x.len()).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("37 {n}");
    n = 0;
    for (_, b) in v.iter().inspect(|_| {}).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("38 {n}");
    n = 0;
    for (_, b) in v.chunks(1).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("39 {n}");
    n = 0;
    for (_, b) in v.windows(2).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("40 {n}");
    n = 0;
    for (_, b) in "abcdef".bytes().map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("41 {n}");
    n = 0;
    for (_, b) in "abcdef".chars().map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("42 {n}");
    n = 0;
    for (_, b) in d.iter().map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("43 {n}");
    n = 0;
    for (_, b) in (1..7i64).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("44 {n}");
    n = 0;
    for (_, b) in m.iter().map(|(a, _)| a).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("45 {n}");
    n = 0;
    for (_, b) in v.iter().copied().map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("46 {n}");
    n = 0;
    for (_, b) in v.iter().enumerate().map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("47 {n}");
    n = 0;
    for (_, b) in v.iter().filter(|x| **x > 1).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("48 {n}");
    n = 0;
    for (_, b) in v.iter().skip_while(|x| **x < 2).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("49 {n}");
    n = 0;
    for (_, b) in v.iter().take_while(|_| true).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("50 {n}");
    n = 0;
    for (_, b) in std::iter::successors(Some(1), |x| Some(x + 1)).take(6).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("51 {n}");
    n = 0;
    for (_, b) in std::iter::successors(Some(1), |x| Some(x + 1)).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("52 {n}");
    n = 0;
    for (_, b) in (0..6i64).rev().map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("53 {n}");
    n = 0;
    for (_, b) in v.iter().take(1).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("54 {n}");
    n = 0;
    for (_, b) in v.iter().map(|x| x + 1).take(3).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("55 {n}");
    n = 0;
    for (_, b) in v.iter().skip(1).step_by(3).map(|x| { n += 1; x }).zip(two.iter()) {
        println!("{b}");
    }
    println!("56 {n}");
    n = 0;
    let _ = n;
}


