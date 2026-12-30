// Positions and counts that the library gives are lengths: nothing is counted below zero.
use std::collections::VecDeque;

fn main() {
    let v = vec![10, 20, 30];
    let s = "a-b-c";
    for (i, x) in v.iter().enumerate() {
        println!("{} {:?} {}", i.saturating_sub(1), i.checked_sub(1), x);
    }
    for (i, c) in s.chars().enumerate() {
        print!("{}{} ", i.wrapping_sub(1) == usize::MAX, c);
    }
    println!();
    for (i, c) in s.char_indices() {
        print!("{:?}{} ", i.checked_sub(2), c);
    }
    println!();
    let k = v.iter().position(|&x| x == 10).unwrap();
    println!("{:?} {}", k.checked_sub(1), k.saturating_sub(1));
    println!("{:?}", v.iter().rposition(|&x| x == 10).map(|p| p.checked_sub(1)));
    println!("{:?}", v.iter().position(|&x| x == 30).and_then(|p| p.checked_sub(3)));
    println!("{:?}", s.find('a').map(|p| p.saturating_sub(1)));
    println!("{:?}", s.find("-").map(|p| p.checked_sub(2)));
    println!("{:?}", s.rfind('-').map(|p| p.checked_sub(4)));
    println!("{:?}", s.find(|c: char| c == 'b').and_then(|p| p.checked_sub(3)));
    println!("{:?}", s.match_indices("-").map(|(i, _)| i.checked_sub(2)).collect::<Vec<_>>());
    println!("{:?}", s.matches('-').count().checked_sub(3));
    println!("{:?}", v.iter().filter(|x| **x > 10).count().checked_sub(3));
    println!("{:?}", s.chars().count().checked_sub(6));
    println!("{:?}", s.split('-').count().checked_sub(4));
    println!("{:?}", s.lines().count().checked_sub(2));
    match v.binary_search(&10) {
        Ok(at) => println!("{:?}", at.checked_sub(1)),
        Err(at) => println!("no {}", at),
    }
    match v.binary_search(&5) {
        Ok(at) => println!("{}", at),
        Err(at) => println!("no {:?}", at.checked_sub(1)),
    }
    println!("{:?}", v.partition_point(|&x| x < 5).checked_sub(1));
    println!("{}", 'é'.len_utf8().saturating_sub(5));
    let pairs: Vec<(usize, char)> = s.char_indices().collect();
    println!("{:?} {:?}", pairs[0], pairs[0].0.checked_sub(1));
    let numbered: Vec<(usize, &i32)> = v.iter().enumerate().collect();
    println!("{:?}", numbered.iter().map(|(i, x)| (i.saturating_sub(1), **x)).collect::<Vec<_>>());
    println!("{:?}", v.iter().enumerate().map(|(i, x)| i.wrapping_sub(1).wrapping_add(*x as usize)).collect::<Vec<_>>());
    println!("{:?}", v.iter().enumerate().filter(|(i, _)| i.checked_sub(1).is_some()).map(|(i, _)| i).collect::<Vec<_>>());
    let best = v.iter().enumerate().max_by_key(|(_, x)| **x).map(|(i, _)| i).unwrap();
    println!("{} {:?}", best, best.checked_sub(3));
    let mut q: VecDeque<i32> = VecDeque::new();
    q.push_back(1);
    println!("{:?} {:?}", q.len().checked_sub(2), v.len().checked_sub(q.len()));
    // Kept as a number of another kind, it is one of that kind.
    let at = k as i64 - 1;
    let wide: u64 = k as u64;
    println!("{} {:?} {}", at, wide.checked_sub(1), (k as i32 - 1).abs());
    let mut total = 0usize;
    for (i, _) in v.iter().enumerate() {
        total += i;
    }
    println!("{} {:?}", total, total.checked_sub(4));
}
