use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet};
use std::fmt;
#[derive(Clone, Debug)]
struct Job { id: i32, rank: i32 }
impl PartialEq for Job { fn eq(&self, o: &Self) -> bool { self.rank == o.rank } }
impl Eq for Job {}
impl Ord for Job { fn cmp(&self, o: &Self) -> Ordering { o.rank.cmp(&self.rank) } }
impl PartialOrd for Job { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
impl fmt::Display for Job { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "<{}>", self.id) } }
fn main() {
    let all: Vec<Job> = [(1, 5), (2, 9), (3, 5), (4, 1)].iter().map(|&(id, rank)| Job { id, rank }).collect();
    let ids = |v: &[Job]| v.iter().map(|j| j.id).collect::<Vec<_>>();
    let mut v = all.clone(); v.sort(); println!("{:?}", ids(&v));
    let mut v = all.clone(); v.sort_by(|a, b| b.cmp(a)); println!("{:?}", ids(&v));
    println!("{} {}", all.iter().max().unwrap(), all.iter().min().unwrap());
    println!("{} {}", all.contains(&Job { id: 0, rank: 9 }), all.contains(&Job { id: 1, rank: 7 }));
    println!("{:?}", all.iter().position(|j| *j == Job { id: 0, rank: 1 }));
    let mut h: BinaryHeap<Job> = all.iter().cloned().collect(); println!("{} {}", h.pop().unwrap(), h.pop().unwrap());
    let mut m: BTreeMap<Job, i32> = BTreeMap::new(); for j in &all { *m.entry(j.clone()).or_insert(0) += j.id; }
    println!("{:?}", m.iter().map(|(k, v)| (k.id, *v)).collect::<Vec<_>>());
    let s: BTreeSet<Job> = all.iter().cloned().collect(); println!("{:?}", s.iter().map(|j| j.id).collect::<Vec<_>>());
    let mut d = all.clone(); d.sort(); d.dedup(); println!("{:?}", ids(&d));
    println!("{} {}", all == all.clone(), vec![Job { id: 7, rank: 1 }] == vec![Job { id: 8, rank: 1 }]);
    println!("{:?} {}", (1, Job { id: 1, rank: 2 }) < (1, Job { id: 1, rank: 1 }), Some(Job { id: 1, rank: 3 }) == Some(Job { id: 2, rank: 3 }));
    println!("{}", all.iter().map(|j| j.to_string()).collect::<Vec<_>>().join(","));
    let best = all.iter().max_by_key(|j| (j.rank, j.id)).unwrap(); println!("{best}");
    println!("{:?}", std::cmp::max(all[0].clone(), all[1].clone()).id);
    println!("{:?}", all[0].cmp(&all[1]));
}
