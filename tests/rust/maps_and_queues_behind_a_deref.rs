use std::collections::{BTreeMap, VecDeque};
use std::ops::{Deref, DerefMut};
struct Reg {
    by: BTreeMap<String, u32>,
    hits: u32,
}
impl Deref for Reg {
    type Target = BTreeMap<String, u32>;
    fn deref(&self) -> &Self::Target {
        &self.by
    }
}
impl DerefMut for Reg {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.hits += 1;
        &mut self.by
    }
}
struct Line {
    q: VecDeque<u32>,
    name: &'static str,
}
impl Deref for Line {
    type Target = VecDeque<u32>;
    fn deref(&self) -> &VecDeque<u32> {
        &self.q
    }
}
impl DerefMut for Line {
    fn deref_mut(&mut self) -> &mut VecDeque<u32> {
        &mut self.q
    }
}
struct Text {
    s: String,
    n: u8,
}
impl Deref for Text {
    type Target = String;
    fn deref(&self) -> &String {
        &self.s
    }
}
impl DerefMut for Text {
    fn deref_mut(&mut self) -> &mut String {
        &mut self.s
    }
}
fn main() {
    let mut r = Reg {
        by: BTreeMap::new(),
        hits: 0,
    };
    *r.entry("a".to_string()).or_insert(0) += 2;
    *r.entry("a".to_string()).or_insert(0) += 3;
    r.entry("b".into()).or_default();
    println!("{:?} {}", *r, r.hits);
    println!("{:?}", r.first_key_value());
    println!("{:?}", r.remove("a"));
    println!("{}", r.len());
    println!("{}", r.contains_key("b"));
    for (k, v) in r.iter_mut() {
        *v += k.len() as u32;
    }
    println!("{:?} {}", r.values().sum::<u32>(), r.hits);
    let mut l = Line {
        q: VecDeque::new(),
        name: "l",
    };
    l.push_back(1);
    l.push_back(2);
    l.push_front(0);
    while let Some(x) = l.pop_front() {
        print!("{}{} ", l.name, x);
    }
    println!("{:?} {:?}", l.front(), l.is_empty());
    let mut t = Text {
        s: "abc".into(),
        n: 1,
    };
    t.push('d');
    t.insert(0, 'z');
    t.truncate(4);
    *t += "!";
    println!("{} {}", *t, t.len());
    println!("{:?}", t.pop());
    println!("{}", t.n);
    let part: String = t.drain(..2).collect();
    println!("{} {}", part, *t);
    let v = vec![3, 1];
    println!(
        "{:?} {:?}",
        Iterator::max(v.iter()),
        Iterator::min_by_key(v.iter(), |x| **x)
    );
}
