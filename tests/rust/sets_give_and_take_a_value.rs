use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

struct Seen {
    ids: BTreeSet<u32>,
    names: HashSet<String>,
    by: BTreeMap<u32, char>,
}
impl Seen {
    fn ids(&self) -> &BTreeSet<u32> {
        &self.ids
    }
    fn forget(&mut self, id: &u32) -> Option<u32> {
        self.ids.take(id)
    }
    fn has(&self, id: u32) -> bool {
        self.ids.get(&id).is_some()
    }
    fn first_ids(&self, n: usize) -> Vec<u32> {
        self.ids.iter().take(n).copied().collect()
    }
    fn nth_id(&self, n: usize) -> Option<&u32> {
        self.ids.iter().nth(n)
    }
}

fn some_of(s: &BTreeSet<i32>, n: usize) -> Vec<i32> {
    s.iter().take(n).cloned().collect()
}
fn at(s: &BTreeSet<i32>, n: usize) -> i32 {
    *s.iter().nth(n).unwrap_or(&-1)
}

fn main() {
    let mut s: BTreeSet<i32> = (1..=9).map(|x| x * 2).collect();
    let gone = vec![4, 5, 6];
    for x in &gone {
        println!("{:?}", s.take(x));
    }
    for x in gone.iter() {
        println!("{:?} {:?}", s.get(x), s.contains(x));
    }
    println!("{:?}", s);
    let n = 2;
    println!("{:?} {:?}", some_of(&s, n), some_of(&s, 100));
    println!("{} {}", at(&s, 1), at(&s, 50));
    let it = s.iter();
    let few: Vec<_> = it.take(n + 1).collect();
    println!("{:?}", few);
    let it = s.iter();
    println!(
        "{:?} {:?}",
        it.clone().take(n).collect::<Vec<_>>(),
        it.max()
    );
    println!("{}", s.iter().take(n).sum::<i32>());
    println!(
        "{}",
        s.iter()
            .rev()
            .take(n)
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );
    println!("{}", s.iter().skip(1).take(n).count());
    for x in s.iter().take(n) {
        print!("{} ", x);
    }
    println!();
    for (i, x) in s.iter().enumerate().take(n) {
        print!("{}:{} ", i, x);
    }
    println!();
    println!("{:?}", s.iter().copied().take(n).collect::<BTreeSet<i32>>());
    println!("{:?}", s.range(3..).take(n).collect::<Vec<_>>());
    println!("{:?} {:?}", s.range(3..).nth(1), s.iter().next());
    println!("{:?} {:?}", s.iter().next_back(), s.iter().last());
    let mut seen = Seen {
        ids: BTreeSet::from([7, 8, 1]),
        names: HashSet::new(),
        by: BTreeMap::new(),
    };
    println!("{:?} {:?}", seen.forget(&7), seen.forget(&0));
    println!(
        "{} {} {:?} {:?} {:?}",
        seen.has(1),
        seen.has(0),
        seen.first_ids(1),
        seen.nth_id(1),
        seen.nth_id(2)
    );
    println!("{:?} {:?}", seen.ids().get(&8), seen.ids().get(&1));
    println!(
        "{:?} {:?}",
        seen.ids().iter().take(n).collect::<Vec<_>>(),
        seen.ids().iter().nth(0)
    );
    seen.names.insert("ann".to_string());
    println!("{:?} {:?}", seen.names.get("ann"), seen.names.get("bob"));
    if let Some(name) = seen.names.take("ann") {
        println!("took {}", name);
    }
    println!("{}", seen.names.len());
    seen.by.insert(3, 'c');
    seen.by.insert(1, 'a');
    println!("{:?} {:?}", seen.by.iter().nth(1), seen.by.iter().nth(3));
    println!("{:?} {:?}", seen.by.get(&1), seen.by.get(&0));
    println!(
        "{:?}",
        seen.by
            .iter()
            .take(n)
            .map(|(k, v)| format!("{k}{v}"))
            .collect::<Vec<_>>()
    );
    let m: HashMap<i32, i32> = [(1, 5)].into_iter().collect();
    println!(
        "{:?} {:?} {:?}",
        m.iter().nth(0),
        m.iter().nth(1),
        m.get(&1)
    );
    println!("{:?} {:?}", m.keys().nth(0), m.values().nth(1));
    let d: VecDeque<i32> = [5, 6, 7].into();
    println!(
        "{:?} {:?} {:?}",
        d.iter().nth(1),
        d.get(2),
        d.iter().take(n).collect::<Vec<_>>()
    );
    let chars: BTreeSet<char> = "hello".chars().collect();
    println!(
        "{:?} {:?}",
        chars.iter().take(n).collect::<String>(),
        chars.iter().nth(1)
    );
    let word: String = "abcdef".chars().take(n).collect();
    let limit = 3;
    let v = vec![9, 8, 7, 6, 5];
    let it = v.iter();
    println!(
        "{} {:?} {:?}",
        word,
        it.take(limit).collect::<Vec<_>>(),
        v.iter().take(limit).max()
    );
    let pair: BTreeSet<(i32, i32)> = [(1, 2), (0, 3)].into_iter().collect();
    println!(
        "{:?} {:?}",
        pair.get(&(0, 3)),
        pair.iter().take(limit).collect::<Vec<_>>()
    );
    let bools: BTreeSet<bool> = [true].into_iter().collect();
    println!("{:?} {:?}", bools.get(&true), bools.get(&false));
}
