use std::collections::{BTreeMap, BTreeSet};
fn main() {
    let m: BTreeMap<i32, i32> = BTreeMap::new();
    let s: BTreeSet<i32> = BTreeSet::new();
    let (lo, hi) = (5, 3);
    println!("{} {}", m.range(lo..hi).count(), s.range(lo..=hi).count());
}
