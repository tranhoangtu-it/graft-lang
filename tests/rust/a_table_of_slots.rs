use std::collections::*;
use std::ops::{Index, IndexMut};

#[derive(Debug, Clone, Default)]
struct Slot {
    set: BTreeSet<i32>,
    list: Vec<i32>,
    opt: Option<i32>,
    text: String,
}
struct Table {
    slots: Vec<Slot>,
    other: Slot,
}
impl Table {
    fn slot(&mut self, i: usize) -> &mut Slot {
        if i < self.slots.len() {
            &mut self.slots[i]
        } else {
            &mut self.other
        }
    }
    fn find(&mut self, x: i32) -> Option<&mut Slot> {
        for s in self.slots.iter_mut() {
            if s.list.contains(&x) {
                return Some(s);
            }
        }
        None
    }
    fn at(&mut self, i: usize, j: usize) -> &mut i32 {
        let s = self.slot(i);
        &mut s.list[j]
    }
    fn try_at(&mut self, i: usize) -> Result<&mut i32, String> {
        self.slots[0].list.get_mut(i).ok_or(format!("no {}", i))
    }
}
impl Index<usize> for Table {
    type Output = Slot;
    fn index(&self, i: usize) -> &Slot {
        if i < self.slots.len() {
            &self.slots[i]
        } else {
            &self.other
        }
    }
}
impl IndexMut<usize> for Table {
    fn index_mut(&mut self, i: usize) -> &mut Slot {
        self.slot(i)
    }
}

fn add(v: &mut Vec<i32>, x: i32) -> &mut Vec<i32> {
    v.push(x);
    v
}
fn longest<'a>(a: &'a mut Vec<i32>, b: &'a mut Vec<i32>) -> &'a mut Vec<i32> {
    if a.len() >= b.len() {
        a
    } else {
        b
    }
}

fn main() {
    let mut t = Table {
        slots: vec![Slot::default(), Slot::default()],
        other: Slot::default(),
    };
    t[0].set.insert(4);
    t[0].set.insert(9);
    t[1].list.extend([1, 2, 3]);
    t[5].text.push_str("other");
    t[0].opt = Some(1);
    println!("{:?} {:?}", t[0].set.take(&4), t[0].set.get(&9));
    println!("{:?} {:?}", t[0].opt.take(), t[0].opt);
    *t[0].opt.get_or_insert(5) += 1;
    if let Some(s) = t.find(2) {
        s.list.retain(|x| *x != 2);
        s.opt = Some(0);
    }
    if let Some(Slot { opt: Some(0), .. }) = t.find(3) {
        println!("opt zero");
    }
    match t.find(100) {
        Some(s) => s.list.clear(),
        None => println!("none"),
    }
    *t.at(1, 0) = 11;
    *t.at(1, 1) += 5;
    println!("{:?} {:?}", t[1].list, t[0].opt);
    t.slot(0).list.push(6);
    match t.try_at(0) {
        Ok(x) => *x += 1,
        Err(e) => println!("{}", e),
    }
    match t.try_at(3) {
        Ok(x) => *x += 1,
        Err(e) => println!("{}", e),
    }
    if let Ok(7) = t.try_at(0) {
        println!("seven");
    }
    let s = t.slot(0);
    s.text = "x".to_string();
    s.list[0] = -1;
    std::mem::swap(&mut t[0].list, &mut Vec::new());
    println!("{:?} {:?} {:?}", t.slots, t.other.text, t[7].text.len());
    let mut v = vec![];
    add(add(&mut v, 1), 2).push(3);
    println!("{:?}", v);
    let mut w = vec![9];
    longest(&mut v, &mut w).push(4);
    longest(&mut v, &mut w)[0] = 100;
    println!("{:?} {:?}", v, w);
    let mut m: BTreeMap<&str, BTreeSet<u8>> = BTreeMap::new();
    m.entry("a").or_default().insert(3);
    m.entry("a").or_default().insert(5);
    println!(
        "{:?} {:?}",
        m.get_mut("a").and_then(|s| s.take(&3)),
        m.get("a").and_then(|s| s.get(&5))
    );
    println!("{:?}", m["a"].get(&3));
    if let Some(s) = m.get_mut("a") {
        s.remove(&5);
        s.insert(6);
    }
    println!("{:?}", m);
}
