use std::collections::{BTreeMap, HashMap};
use std::iter::FromIterator;
#[derive(Debug, Default, Clone, PartialEq)]
struct Bag {
    items: BTreeMap<String, usize>,
    total: usize,
}
impl Bag {
    fn add(&mut self, s: &str) {
        *self.items.entry(s.to_string()).or_insert(0) += 1;
        self.total += 1;
    }
}
impl Extend<String> for Bag {
    fn extend<I: IntoIterator<Item = String>>(&mut self, iter: I) {
        for s in iter {
            self.add(&s);
        }
    }
}
impl<'a> Extend<&'a str> for Bag {
    fn extend<I: IntoIterator<Item = &'a str>>(&mut self, iter: I) {
        for s in iter {
            self.add(s);
        }
    }
}
impl FromIterator<String> for Bag {
    fn from_iter<I: IntoIterator<Item = String>>(iter: I) -> Self {
        let mut b = Bag::default();
        b.extend(iter);
        b
    }
}
impl<'a> FromIterator<&'a str> for Bag {
    fn from_iter<I: IntoIterator<Item = &'a str>>(iter: I) -> Self {
        iter.into_iter().map(str::to_string).collect()
    }
}
impl IntoIterator for Bag {
    type Item = (String, usize);
    type IntoIter = std::collections::btree_map::IntoIter<String, usize>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}
impl<'a> IntoIterator for &'a Bag {
    type Item = (&'a String, &'a usize);
    type IntoIter = std::collections::btree_map::Iter<'a, String, usize>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}
fn main() {
    let mut b: Bag = "a b a c".split(' ').collect();
    println!("{:?}", b);
    b.extend(vec!["c".to_string(), "d".to_string()]);
    b.extend("x y".split(' '));
    for (k, n) in &b {
        println!("{} {}", k, n);
    }
    let c: Bag = vec!["q".to_string()].into_iter().collect();
    println!("{:?}", c);
    println!("{}", Bag::from_iter(vec!["z".to_string()]).total);
    for (k, n) in b {
        println!("{}{}", k, n);
    }
}
