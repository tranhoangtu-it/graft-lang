// `m.entry(key)` as a value: what is under a key can be looked at, changed and taken out, and where
// there is nothing something can be put.
use std::collections::hash_map::Entry;
use std::collections::BTreeMap;
use std::collections::HashMap;

fn entry_match() {
    let mut m: HashMap<String, i32> = HashMap::new();
    m.insert("a".to_string(), 1);
    for k in ["a", "b"] {
        match m.entry(k.to_string()) {
            Entry::Occupied(mut o) => {
                *o.get_mut() += 10;
                println!("had {} {}", o.key(), o.get());
            }
            Entry::Vacant(v) => {
                println!("new {}", v.key());
                v.insert(5);
            }
        }
    }
    println!("{} {}", m["a"], m["b"]);
}

fn entry_match_btree() {
    let mut m: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    for k in [1, 2, 1] {
        match m.entry(k) {
            std::collections::btree_map::Entry::Occupied(mut o) => {
                o.get_mut().push(k);
            }
            std::collections::btree_map::Entry::Vacant(v) => {
                v.insert(vec![]);
            }
        }
    }
    println!("{:?}", m);
}

fn entry_occ_remove() {
    let mut m: HashMap<i32, i32> = HashMap::from([(1, 1), (2, 5)]);
    for k in 1..=3 {
        if let Entry::Occupied(o) = m.entry(k) {
            if *o.get() == 1 {
                println!("removed {}", o.remove());
            }
        }
    }
    println!("{:?}", m);
}

fn entry_occ_remove_entry() {
    let mut m: HashMap<i32, i32> = HashMap::from([(1, 1), (2, 5)]);
    if let Entry::Occupied(o) = m.entry(2) {
        let (k, v) = o.remove_entry();
        println!("{} {}", k, v);
    }
    println!("{:?}", m);
}

fn entry_occ_insert() {
    let mut m: HashMap<i32, i32> = HashMap::from([(1, 1), (2, 5)]);
    if let Entry::Occupied(mut o) = m.entry(2) {
        let old = o.insert(9);
        println!("{}", old);
    }
    println!("{}", m[&2]);
}

fn entry_into_mut() {
    let mut m: HashMap<&str, i32> = HashMap::new();
    let x: &mut i32 = match m.entry("a") {
        Entry::Occupied(o) => o.into_mut(),
        Entry::Vacant(v) => v.insert(1),
    };
    *x += 1;
    println!("{:?}", m);
}

fn entry_full_path() {
    let mut m: HashMap<&str, i32> = HashMap::new();
    match m.entry("a") {
        std::collections::hash_map::Entry::Occupied(o) => println!("{}", o.get()),
        std::collections::hash_map::Entry::Vacant(v) => {
            let r = v.insert(3);
            println!("{}", r);
        }
    }
    println!("{:?}", m);
}

fn entry_into_key() {
    let mut m: HashMap<String, i32> = HashMap::new();
    if let Entry::Vacant(v) = m.entry("a".to_string()) {
        let k = v.into_key();
        println!("{}", k);
    }
    println!("{:?}", m);
}

fn entry_var() {
    let mut m: HashMap<String, i32> = HashMap::new();
    let e = m.entry("a".to_string());
    *e.or_insert(0) += 3;
    println!("{:?}", m);
    println!("{}", m.entry("b".into()).key());
}

fn or_insert_with_key() {
    let mut m: HashMap<String, usize> = HashMap::new();
    let n = m.entry("abc".to_string()).or_insert_with_key(|k| k.len());
    *n += 1;
    println!("{:?}", m);
}

fn and_modify() {
    let mut m: HashMap<char, i32> = HashMap::new();
    for c in "aab".chars() {
        m.entry(c).and_modify(|n| *n += 1).or_insert(1);
    }
    println!("{} {}", m[&'a'], m[&'b']);
}

fn and_modify_default() {
    let mut m: BTreeMap<char, i32> = BTreeMap::new();
    for c in "aab".chars() {
        *m.entry(c).and_modify(|n| *n += 10).or_default() += 1;
    }
    println!("{:?}", m);
}

fn first_entry() {
    let mut m = BTreeMap::from([(1, 'a'), (2, 'b'), (3, 'c')]);
    if let Some(mut e) = m.first_entry() {
        println!("{} {}", e.key(), e.get());
        *e.get_mut() = 'z';
    }
    if let Some(e) = m.last_entry() {
        println!("{:?}", e.remove());
    }
    println!("{:?}", m);
}

fn first_entry_remove() {
    let mut m = BTreeMap::from([(1, 2), (2, 1)]);
    while let Some(mut e) = m.first_entry() {
        *e.get_mut() -= 1;
        if *e.get() == 0 {
            e.remove();
        }
    }
    println!("{:?} {}", m, m.is_empty());
}

fn last_entry_count() {
    let mut m: BTreeMap<i32, i32> = BTreeMap::new();
    println!("{}", m.last_entry().is_none());
    m.insert(3, 1);
    let mut e = m.last_entry().unwrap();
    *e.get_mut() += 1;
    println!("{:?}", m);
}

fn entry_nested() {
    let mut m: HashMap<String, HashMap<String, i32>> = HashMap::new();
    *m.entry("a".into())
        .or_default()
        .entry("b".into())
        .or_insert(0) += 5;
    println!("{:?}", m);
}

struct Store {
    items: HashMap<u32, String>,
    hits: u32,
}
impl Store {
    fn put(&mut self, id: u32, name: &str) -> Result<(), String> {
        match self.items.entry(id) {
            Entry::Occupied(e) => {
                self.hits += 1;
                Err(format!("{} is {}", id, e.get()))
            }
            Entry::Vacant(e) => {
                e.insert(name.to_string());
                Ok(())
            }
        }
    }
}
fn entry_struct_field() {
    let mut s = Store {
        items: HashMap::new(),
        hits: 0,
    };
    println!("{:?} {:?} {}", s.put(1, "a"), s.put(1, "b"), s.hits);
    println!("{:?}", s.items);
}

fn add(m: &mut HashMap<String, i32>, k: &str) -> bool {
    match m.entry(k.to_owned()) {
        Entry::Occupied(_) => false,
        Entry::Vacant(slot) => {
            slot.insert(1);
            true
        }
    }
}
fn entry_return() {
    let mut m = HashMap::new();
    println!("{} {} {:?}", add(&mut m, "x"), add(&mut m, "x"), m);
}

fn entry_if_let_else() {
    let mut m: HashMap<&str, u32> = HashMap::new();
    for w in ["x", "y", "x"] {
        if let Entry::Vacant(e) = m.entry(w) {
            e.insert(1);
        } else {
            println!("dup {}", w);
        }
    }
    println!("{}", m.len());
}

fn entry_or_insert_entry() {
    let mut m: HashMap<&str, Vec<u32>> = HashMap::new();
    m.entry("a").or_insert_with(Vec::new).push(1);
    m.entry("a").or_insert_with(|| vec![9]).push(2);
    println!("{:?}", m);
}

fn main() {
    entry_match();
    entry_match_btree();
    entry_occ_remove();
    entry_occ_remove_entry();
    entry_occ_insert();
    entry_into_mut();
    entry_full_path();
    entry_into_key();
    entry_var();
    or_insert_with_key();
    and_modify();
    and_modify_default();
    first_entry();
    first_entry_remove();
    last_entry_count();
    entry_nested();
    entry_struct_field();
    entry_return();
    entry_if_let_else();
    entry_or_insert_entry();
}
