use std::collections::{BTreeMap, BTreeSet, HashSet};
fn main() {
    let a: BTreeSet<i32> = [1, 2, 3].into_iter().collect();
    let b: BTreeSet<i32> = [3, 4].into_iter().collect();
    println!("{:?}", a.symmetric_difference(&b).collect::<Vec<_>>());
    println!("{:?}", a.union(&b).collect::<Vec<_>>());
    println!("{:?}", a.intersection(&b).cloned().collect::<Vec<i32>>());
    println!("{:?}", a.difference(&b).collect::<Vec<_>>());
    println!("{:?}", a.iter().collect::<Vec<_>>());
    let h: HashSet<i32> = [7].into_iter().collect();
    println!(
        "{:?} {:?}",
        h.iter().collect::<Vec<_>>(),
        h.union(&h).collect::<Vec<_>>()
    );
    let m: BTreeMap<i32, &str> = [(1, "a"), (2, "b")].into_iter().collect();
    println!(
        "{:?} {:?}",
        m.keys().collect::<Vec<_>>(),
        m.iter().collect::<Vec<_>>()
    );
    let u = a.union(&b).collect::<BTreeSet<_>>();
    println!("{:?}", u);
    let mut it = "abc".chars();
    it.next();
    println!("{}", it.as_str());
}
