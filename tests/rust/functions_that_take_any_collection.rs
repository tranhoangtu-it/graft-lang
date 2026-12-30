// A function of the program that takes an iterator is handed what goes through any collection.
use std::collections::*;

fn total<'a>(it: impl Iterator<Item = &'a i32>) -> i32 {
    it.fold(7, |a, b| a * 2 + b)
}

fn sorted<T: Ord>(it: impl Iterator<Item = T>) -> Vec<T> {
    let mut v: Vec<T> = it.collect();
    v.sort();
    v
}

fn max<I: IntoIterator<Item = i32>>(all: I) -> i32 {
    all.into_iter().fold(100, |a, b| a.max(b))
}

fn main() {
    let ordered: BTreeSet<i32> = [3, 1, 2].into_iter().collect();
    println!("{} {}", total(ordered.iter()), max(ordered.iter().copied()));
    let some: HashSet<i32> = [3, 1].into_iter().collect();
    println!("{:?} {:?}", sorted(some.iter()), sorted(some.iter().copied()));
    println!("{:?} {}", sorted(some.into_iter()), max(ordered));
    let ages: HashMap<String, i32> = [("ann".to_string(), 1), ("bo".to_string(), 5)].into_iter().collect();
    println!("{:?} {:?}", sorted(ages.keys()), sorted(ages.values().copied()));
    println!("{:?} {}", sorted(ages.iter()), total(ages.values().filter(|x| **x > 1)));
    println!("{:?}", sorted(ages.into_iter()));
    let queue: VecDeque<i32> = [3, 1].into_iter().collect();
    println!("{:?} {}", sorted(queue.iter()), total(queue.iter()));
    let byname: BTreeMap<&str, i32> = [("b", 2), ("a", 1)].into_iter().collect();
    println!("{:?}", sorted(byname.iter()));
    println!("{:?}", sorted(byname.into_iter()));
}
