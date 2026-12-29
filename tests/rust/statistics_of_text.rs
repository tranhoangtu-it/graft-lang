use std::collections::{BTreeMap, HashMap, HashSet};

const TEXT: &str = "The quick brown fox jumps over the lazy dog.
The dog sleeps; the fox runs away!
A quick test, a slow test.";

static STOP: [&str; 3] = ["the", "a", "over"];

fn normalize(word: &str) -> String {
    word.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

fn main() {
    let words: Vec<String> = TEXT.split_whitespace().map(normalize).filter(|w| !w.is_empty()).collect();
    let mut freq: HashMap<&str, usize> = HashMap::new();
    for w in &words { *freq.entry(w.as_str()).or_insert(0) += 1; }
    let mut top: Vec<(&str, usize)> = freq.iter().map(|(k, v)| (*k, *v)).collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    for (word, count) in top.iter().take(5) { println!("{:<8}{:>3} {}", word, count, "#".repeat(*count)); }
    let mut by_len: BTreeMap<usize, Vec<&String>> = BTreeMap::new();
    for w in words.iter() { by_len.entry(w.len()).or_default().push(w); }
    for (len, list) in &by_len { println!("{len}: {list:?}"); }
    let unique: HashSet<&String> = words.iter().collect();
    println!("{} words, {} unique, {} lines", words.len(), unique.len(), TEXT.lines().count());
    let avg = words.iter().map(|w| w.len()).sum::<usize>() as f64 / words.len() as f64;
    println!("average {:.3}", avg);
    let longest = words.iter().max_by_key(|w| w.len()).unwrap();
    println!("longest {:?} stop {}", longest, words.iter().filter(|w| STOP.contains(&w.as_str())).count());
    let caps: String = TEXT.split(' ').map(|w| {
        let mut c = w.chars();
        match c.next() {
            Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            None => String::new(),
        }
    }).collect::<Vec<_>>().join(" ");
    println!("{}", caps);
    let vowels = TEXT.chars().filter(|c| "aeiou".contains(*c)).count();
    println!("{vowels}");
    println!("{:#?}", by_len.iter().next());
}
