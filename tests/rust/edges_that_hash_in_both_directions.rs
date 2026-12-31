use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
#[derive(Debug, Clone, Copy, Eq)]
struct Edge {
    a: u32,
    b: u32,
    w: u32,
}
impl PartialEq for Edge {
    fn eq(&self, o: &Edge) -> bool {
        (self.a, self.b) == (o.a, o.b) || (self.a, self.b) == (o.b, o.a)
    }
}
impl Hash for Edge {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let (x, y) = if self.a < self.b {
            (self.a, self.b)
        } else {
            (self.b, self.a)
        };
        x.hash(state);
        y.hash(state);
    }
}
#[derive(Debug, PartialEq, Eq, Hash, Clone)]
struct Trip {
    edge: Edge,
    day: u8,
}
#[derive(Debug)]
struct Tag<'a> {
    text: &'a str,
}
impl<'a> PartialEq for Tag<'a> {
    fn eq(&self, o: &Self) -> bool {
        self.text.len() == o.text.len()
    }
}
impl<'a> Eq for Tag<'a> {}
impl<'a> Hash for Tag<'a> {
    fn hash<H>(&self, h: &mut H)
    where
        H: Hasher,
    {
        h.write_usize(self.text.len());
    }
}
fn main() {
    let edges: HashSet<Edge> = [(1, 2), (2, 1), (2, 3), (3, 2)]
        .iter()
        .map(|&(a, b)| Edge { a, b, w: a })
        .collect();
    println!(
        "{} {}",
        edges.len(),
        edges.contains(&Edge { a: 3, b: 2, w: 0 })
    );
    let mut days: HashMap<Trip, u32> = HashMap::new();
    *days
        .entry(Trip {
            edge: Edge { a: 1, b: 2, w: 0 },
            day: 1,
        })
        .or_default() += 1;
    *days
        .entry(Trip {
            edge: Edge { a: 2, b: 1, w: 9 },
            day: 1,
        })
        .or_default() += 1;
    println!("{} {:?}", days.len(), days.values().max());
    let mut tags = HashSet::new();
    let kept: Vec<&str> = ["a", "bb", "c", "dd", "eee"]
        .into_iter()
        .filter(|t| tags.insert(Tag { text: t }))
        .collect();
    println!("{:?}", kept);
    let lens: BTreeSet<usize> = tags.iter().map(|t| t.text.len()).collect();
    println!("{:?}", lens);
}
