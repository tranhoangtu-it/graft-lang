use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
fn main() {
    let text = "the quick brown fox jumps over the lazy dog the end";
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for w in text.split_whitespace() { *count.entry(w).or_insert(0) += 1; }
    println!("{:?} {}", count, count.len());
    for (w, n) in &count { if *n > 1 { println!("{w}: {n}"); } }
    for (_, n) in count.iter_mut() { *n *= 10; }
    println!("{:?} {:?} {:?}", count.first_key_value(), count.last_key_value(), count.get("fox"));
    count.remove("the");
    println!("{:?}", count.keys().collect::<Vec<_>>());
    let mut by_len: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for w in text.split(' ') { by_len.entry(w.len()).or_default().push(w.to_string()); }
    for (k, v) in by_len.range(4..) { println!("{k} {}", v.join(",")); }
    println!("{:?}", by_len.range(..4).map(|(k, _)| *k).collect::<Vec<_>>());
    by_len.insert(1, vec!["a".into()]);
    println!("{:?} {:?}", by_len.pop_first(), by_len.values().map(|v| v.len()).sum::<usize>());
    let mut s: BTreeSet<i32> = [5, 1, 4, 1, 3].into_iter().collect();
    println!("{:?}", s); println!("{} {} {:?}", s.insert(2), s.insert(2), s.contains(&4));
    println!("{:?} {:?} {:?}", s.iter().next(), s.iter().next_back(), s.range(2..=4).collect::<Vec<_>>());
    println!("{:?} {:?}", s.first(), s.last());
    let t: BTreeSet<i32> = BTreeSet::from([4, 9]);
    println!("{:?} {:?} {:?}", s.union(&t).collect::<Vec<_>>(), s.intersection(&t).collect::<Vec<_>>(), s.difference(&t).cloned().collect::<BTreeSet<i32>>());
    while let Some(x) = s.pop_first() { print!("{x} "); }
    println!("{}", s.is_empty());
    let m: BTreeMap<i32, char> = (0..3).map(|i| (3 - i, (b'a' + i as u8) as char)).collect();
    println!("{:?} {}", m, m[&2]);
    let h: HashMap<i32, i32> = HashMap::from([(1, 2)]);
    let sorted: BTreeMap<_, _> = h.into_iter().collect();
    println!("{:?}", sorted);
    let q: VecDeque<i32> = (1..5).collect();
    for x in &q { print!("{} ", x); }
    println!("{} {:?}", q[2], q.iter().rev().collect::<Vec<_>>());
    println!("{:?}", "a1b22c".split(|c: char| c.is_ascii_digit()).collect::<Vec<_>>());
    println!("{:?}", "x, y;z".split([',', ';']).map(str::trim).collect::<Vec<_>>());
    println!("{:?} {}", "--ab--".trim_matches('-'), "Hello".contains(char::is_uppercase));
    let c = 'l';
    println!("{} {:?} {:?}", "hello".replace(c, "L"), "hello".find(c), "a=b=c".split_once('='));
    println!("{:?}", std::iter::successors(Some(1), |x| Some(x * 3)).take(5).collect::<Vec<i32>>());
    println!("{:?}", std::iter::successors(Some(100), |&x| if x > 1 { Some(x / 2) } else { None }).collect::<Vec<i32>>());
    println!("{:?}", [1, 2, 3].iter().try_fold(0i32, |a, &x| a.checked_add(x)));
    println!("{:?}", (1..=3).flat_map(|n| std::iter::repeat(n).take(n)).collect::<Vec<usize>>());
}
