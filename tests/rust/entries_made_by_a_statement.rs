use std::collections::{BTreeMap, HashMap};
fn main() {
    let mut out: HashMap<String, Vec<i32>> = HashMap::new();
    let section = "a".to_string();
    out.entry(section.clone()).or_default();
    out.entry("b".to_string()).or_insert(vec![1]);
    out.entry("c".to_string()).or_insert_with(Vec::new);
    out.entry(section.clone()).or_default();
    out.entry("b".to_string()).or_insert(vec![2, 3]);
    out.entry(section).or_default().push(7);
    let mut names: Vec<_> = out.iter().collect();
    names.sort();
    println!("{} {:?}", out.len(), names);
    let mut counts: BTreeMap<char, usize> = BTreeMap::new();
    for c in "abca".chars() {
        counts.entry(c).or_default();
        counts.entry(c).or_insert(0);
        counts.entry(c).or_insert_with(|| 5);
        *counts.entry(c).or_default() += 1;
    }
    counts.entry('z').or_default();
    println!("{:?}", counts);
    let mut nested: HashMap<u8, HashMap<u8, String>> = HashMap::new();
    nested.entry(1).or_default();
    nested.entry(1).or_default().entry(2).or_default();
    nested.entry(1).or_default().entry(2).or_insert_with(String::new).push('x');
    println!("{:?}", nested);
}
