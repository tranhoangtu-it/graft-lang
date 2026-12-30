// What the entry of a map gives is there afterwards, also when it is only looked at, and a number
// that is read out of it leaves the map free.
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Default)]
struct Shelf {
    books: Vec<String>,
    loans: u32,
}

impl Shelf {
    fn count(&self) -> usize {
        self.books.len()
    }
    fn lend(&mut self) -> u32 {
        self.loans += 1;
        self.loans
    }
}

struct Ids {
    known: HashMap<String, usize>,
}

impl Ids {
    fn of(&mut self, name: &str) -> usize {
        let next = self.known.len();
        let id = *self.known.entry(name.to_string()).or_insert(next);
        id * 10
    }
}

fn main() {
    let mut words: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    let n = words.entry("a").or_default().len();
    let none = words.entry("b").or_default().is_empty();
    let has = words.entry("c").or_insert(vec![1, 2]).contains(&2);
    let last = words.entry("d").or_insert_with(|| vec![5, 6]).last().copied();
    let copy = words.entry("e").or_default().clone();
    let sum: u32 = words.entry("c").or_default().iter().sum();
    let first = words.entry("f").or_default().get(0).copied();
    println!("{n} {none} {has} {last:?} {copy:?} {sum} {first:?}");
    println!("{words:?}");

    let mut shelves: BTreeMap<u8, Shelf> = BTreeMap::new();
    println!("{}", shelves.entry(1).or_default().count());
    println!("{}", shelves.entry(2).or_default().lend());
    shelves.entry(2).or_default().books.push("B".into());
    println!("{} {}", shelves.entry(2).or_default().count(), shelves.entry(2).or_default().lend());
    println!("{shelves:?}");

    let mut counts: HashMap<&str, i32> = HashMap::new();
    let zero = *counts.entry("x").or_default();
    counts.insert("y", zero + 2);
    let y = *counts.entry("y").or_insert(9);
    *counts.entry("y").or_default() += y;
    println!("{zero} {y} {} {}", counts["y"], counts.len());

    let mut ids = Ids { known: HashMap::new() };
    println!("{} {} {} {}", ids.of("p"), ids.of("q"), ids.of("p"), ids.known.len());

    let mut deep: HashMap<&str, HashMap<u32, Vec<u32>>> = HashMap::new();
    if deep.entry("a").or_default().is_empty() {
        println!("empty");
    }
    deep.entry("a").or_default().entry(1).or_default().push(5);
    println!("{}", deep.entry("a").or_default().entry(2).or_default().len());
    println!("{} {}", deep["a"].len(), deep["a"][&1].len());
    for x in deep.entry("b").or_default().entry(7).or_insert(vec![3, 4]).iter() {
        println!("{x}");
    }
    let mut seen: HashMap<char, HashSet<char>> = HashMap::new();
    let is_new = seen.entry('a').or_default().insert('b');
    let is_there = seen.entry('c').or_default().contains(&'b');
    println!("{is_new} {is_there} {}", seen.len());
}
