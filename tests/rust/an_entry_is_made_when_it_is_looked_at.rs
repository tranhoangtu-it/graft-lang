// `entry(key).or_default()` makes the entry a map lacks, also where it is only looked at.
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Debug, Default, Clone)]
struct Player {
    points: i32,
    name: String,
}

impl Player {
    fn double(&self) -> i32 {
        self.points * 2
    }

    fn win(&mut self, points: i32) {
        self.points += points;
    }
}

fn main() {
    let mut players: BTreeMap<String, Player> = BTreeMap::new();
    println!("{}", players.entry("a".to_string()).or_default().points);
    println!("{}", players.entry("b".to_string()).or_default().name.len());
    println!("{:?}", players.entry("c".to_string()).or_default().clone());
    let next = players.entry("d".to_string()).or_default().points + 1;
    println!("{next} {}", players.len());
    players.entry("d".to_string()).or_default().points += 2;
    players.entry("e".to_string()).or_default().name.push('x');
    let points = &mut players.entry("e".to_string()).or_default().points;
    *points += 1;
    println!("{:?}", players);
    println!("{}", players.entry("f".to_string()).or_default().double());
    players.entry("f".to_string()).or_default().win(4);
    println!("{} {}", players["f"].double(), players.len());
    let mut last: BTreeMap<u8, Option<u8>> = BTreeMap::new();
    println!("{} {:?}", last.entry(1).or_default().is_none(), last.entry(2).or_default().map(|n| n + 1));
    println!("{:?}", last);

    let mut lists: BTreeMap<u8, Vec<i32>> = BTreeMap::new();
    println!("{} {:?}", lists.entry(1).or_default().len(), lists.entry(2).or_default());
    let sum: i32 = lists.entry(3).or_default().iter().sum();
    let more: Vec<i32> = lists.entry(4).or_insert_with(|| vec![1, 2]).iter().map(|x| x + 1).collect();
    println!("{sum} {:?} {:?}", more, lists);
    for x in lists.entry(5).or_default().iter() {
        println!("{x}");
    }
    for x in lists.entry(4).or_default() {
        *x *= 10;
    }
    println!("{:?} {:?}", lists.entry(6).or_default().first().copied(), lists);
    if lists.entry(7).or_default().is_empty() {
        println!("{}", lists.len());
    }

    let mut counts: HashMap<char, i32> = HashMap::new();
    let first = *counts.entry('a').or_default();
    println!("{first} {:?}", counts);
    if *counts.entry('b').or_insert(0) == 0 {
        println!("{}", counts.len());
    }
    let twice = *counts.entry('c').or_insert(4) * 2;
    println!("{twice} {}", counts.len());
    *counts.entry('a').or_insert(0) += 1;
    *counts.entry('b').or_default() = 7;
    for c in "aab".chars() {
        let n = counts.entry(c).or_insert(0);
        *n += 1;
        if *n > 2 {
            println!("{c} {n}");
        }
    }
    println!("{:?}", counts.into_iter().collect::<BTreeMap<_, _>>());

    let mut nested: BTreeMap<u8, BTreeMap<u8, u8>> = BTreeMap::new();
    *nested.entry(1).or_default().entry(2).or_insert(0) += 1;
    let inner = *nested.entry(1).or_default().entry(2).or_insert(0);
    println!("{inner} {:?}", nested.entry(3).or_default().get(&1));
    if !nested.entry(4).or_default().contains_key(&1) {
        println!("{:?}", nested);
    }
    let mut groups: BTreeMap<u8, BTreeSet<i32>> = BTreeMap::new();
    println!("{:?}", groups.entry(1).or_default().iter().collect::<Vec<_>>());
    println!("{:?}", groups);
}
