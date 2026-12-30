// A loop that takes a collection over lets each value go with its round, and what is left when
// the loop is over. One that only looks leaves them all.
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct N(i64);

impl Drop for N {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

struct Node {
    n: N,
    next: Option<Box<Node>>,
}

struct Registry {
    by_id: BTreeMap<i64, N>,
    waiting: VecDeque<N>,
}

impl Registry {
    fn close(self) -> usize {
        let mut count = 0;
        for (id, n) in self.by_id {
            println!("{} {}", id, n.0);
            count += 1;
        }
        for n in self.waiting {
            println!("waiting {}", n.0);
            count += 1;
        }
        count
    }
}

fn map() -> BTreeMap<String, N> {
    let mut m = BTreeMap::new();
    for i in 1..5 {
        m.insert(format!("k{}", i), N(i));
    }
    m
}

fn queue() -> VecDeque<N> {
    let mut q = VecDeque::new();
    q.push_back(N(2));
    q.push_back(N(3));
    q.push_front(N(1));
    q
}

fn until(m: BTreeMap<String, N>, last: &str) -> i64 {
    let mut sum = 0;
    for (k, v) in m {
        if k == last {
            return sum;
        }
        sum += v.0;
    }
    sum
}

fn chain(from: i64, to: i64) -> Node {
    let next = if from < to {
        Some(Box::new(chain(from + 1, to)))
    } else {
        None
    };
    Node { n: N(from), next }
}

fn second(k: i64) {
    let first = chain(1, 3);
    match first.next {
        Some(b) if b.n.0 == k => println!("it is {}", b.n.0),
        Some(b) => println!("it is no {}", b.n.0),
        None => println!("none"),
    }
    println!("after");
}

fn main() {
    let mut m = BTreeMap::new();
    for i in 1..4 {
        m.insert(i, N(i));
    }
    for (k, v) in &m {
        println!("look {} {}", k, v.0);
    }
    for (k, v) in m {
        println!("{} {}", k, v.0);
        if k == 2 {
            break;
        }
    }
    println!("--");
    println!("{}", until(map(), "k3"));
    println!("--");
    let mut kept = Vec::new();
    for (k, v) in map() {
        if v.0 % 2 == 0 {
            kept.push(v);
        } else {
            println!("not {}", k);
        }
    }
    println!("{}", kept.len());
    println!("--");
    let mut one = HashMap::new();
    one.insert("a", N(10));
    for (k, v) in one {
        println!("{} {}", k, v.0);
    }
    println!("--");
    let q = queue();
    for n in &q {
        println!("look {}", n.0);
    }
    for n in q {
        if n.0 == 2 {
            continue;
        }
        println!("{}", n.0);
    }
    println!("--");
    let mut set = BTreeSet::new();
    for i in [6, 4, 5] {
        set.insert(N(i));
    }
    for n in set.iter() {
        println!("look {}", n.0);
    }
    for n in set {
        println!("{}", n.0);
    }
    println!("--");
    let mut r = Registry {
        by_id: BTreeMap::new(),
        waiting: queue(),
    };
    r.by_id.insert(8, N(8));
    r.by_id.insert(7, N(7));
    println!("{}", r.close());
    println!("--");
    second(2);
    second(9);
    println!("end");
}
