use std::collections::HashMap;

fn root<'a>(mut name: &'a str, parent: &'a HashMap<String, String>) -> &'a str {
    while let Some(p) = parent.get(name) {
        name = p;
    }
    name
}

fn count_steps<'a>(mut at: &'a String, parent: &'a HashMap<String, String>) -> usize {
    let mut steps = 0;
    while let Some(p) = parent.get(at) {
        at = p;
        steps += 1;
    }
    println!("end {}", at);
    steps
}

fn main() {
    let mut parent = HashMap::new();
    parent.insert("a".to_string(), "b".to_string());
    parent.insert("b".to_string(), "c".to_string());
    let start = String::from("a");
    println!("{} {}", root(&start, &parent), start);
    println!("{} {}", count_steps(&start, &parent), start);
    println!("{}", parent.len());
    let mut counts: HashMap<&str, i32> = HashMap::new();
    let mut text = "one two one";
    while let Some(i) = text.find(' ') {
        *counts.entry(&text[..i]).or_insert(0) += 1;
        text = &text[i + 1..];
    }
    *counts.entry(text).or_insert(0) += 1;
    println!("{} {}", counts["one"], counts["two"]);
}
