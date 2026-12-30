// The value for a new entry is worked out in any case, and after the change of an old one.
use std::collections::{BTreeMap, HashMap};

fn say(x: i32) -> i32 {
    println!("say {x}");
    x
}

fn main() {
    let mut m: HashMap<&str, i32> = HashMap::new();
    for _ in 0..2 {
        m.entry("a").and_modify(|x| *x += say(10)).or_insert(say(7));
    }
    m.entry("b").and_modify(|x| *x += say(1)).or_insert_with(|| say(2));
    *m.entry("b").and_modify(|x| *x += say(1)).or_insert(say(3)) += 100;
    println!("{} {}", m["a"], m["b"]);

    let mut names: BTreeMap<i32, Vec<String>> = BTreeMap::new();
    for name in ["Ann", "Bo", "Eve"] {
        let list = names
            .entry(name.len() as i32)
            .and_modify(|all| {
                println!("one more");
                all.push(name.to_string());
            })
            .or_insert(vec![format!("{}{}", name, say(name.len() as i32))]);
        println!("{list:?}");
    }
    println!("{names:?}");
}
