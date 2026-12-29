use std::collections::{BTreeMap, HashMap};
fn main() {
    let mut total = 0usize;
    for round in 0..200 {
        let mut m: HashMap<String, Vec<String>> = HashMap::new();
        let mut b: BTreeMap<String, String> = BTreeMap::new();
        for i in 0..600 {
            m.entry(format!("k{}", i % 97))
                .or_default()
                .push(format!("v{i}"));
            b.insert(format!("k{i:04}"), format!("w{i}"));
        }
        m.retain(|k, v| k.len() > 2 && v.len() % 2 == round % 2);
        b.retain(|k, _| !k.ends_with('7'));
        m.retain(|_, _| true);
        let mut e: HashMap<i32, String> = HashMap::new();
        e.retain(|_, _| true);
        e.insert(1, "x".into());
        e.retain(|_, _| false);
        e.insert(2, "y".into());
        total += m
            .values()
            .map(|v| v.iter().map(|s| s.len()).sum::<usize>())
            .sum::<usize>()
            + b.len()
            + b.values().map(|s| s.len()).sum::<usize>()
            + e.len();
        if round == 3 {
            println!("{} {} {:?}", m.len(), b.len(), b.iter().next());
        }
    }
    println!("{total}");
}
