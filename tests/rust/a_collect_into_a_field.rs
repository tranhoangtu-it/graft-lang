use std::collections::{BTreeMap, HashMap};
struct Big { digits: Vec<u8> }
struct Words { all: Vec<String>, lengths: Vec<usize>, first: Option<char> }
struct Index { by_len: BTreeMap<usize, Vec<String>>, seen: HashMap<String, usize> }
fn parse(s: &str) -> Option<Big> {
    if s.is_empty() {
        return None;
    }
    let b = Big { digits: s.bytes().rev().map(|b| b - b'0').collect() };
    Some(b)
}
fn parse_now(s: &str) -> Option<Big> {
    if s.is_empty() {
        return None;
    }
    Some(Big { digits: s.bytes().map(|b| b - b'0').collect() })
}
fn checked(s: &str) -> Result<Big, String> {
    if s.chars().any(|c| !c.is_ascii_digit()) {
        return Err(format!("no number: {}", s));
    }
    let big = Big { digits: s.bytes().map(|b| b - b'0').filter(|d| *d > 0).collect() };
    Ok(big)
}
fn words(text: &str) -> Option<Words> {
    let w = Words {
        all: text.split_whitespace().map(|w| w.to_string()).collect(),
        lengths: text.split_whitespace().map(|w| w.len()).collect(),
        first: text.chars().next(),
    };
    if w.all.is_empty() { None } else { Some(w) }
}
fn index(text: &str) -> Result<Index, String> {
    let mut by_len: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for w in text.split(' ') {
        by_len.entry(w.len()).or_default().push(w.to_string());
    }
    Ok(Index { by_len, seen: text.split(' ').map(|w| (w.to_string(), w.len())).collect() })
}
fn all_digits(s: &str) -> Option<Vec<u32>> {
    s.chars().map(|c| c.to_digit(10)).collect()
}
fn main() {
    println!("{:?}", parse("123").map(|b| b.digits));
    println!("{:?}", parse("").map(|b| b.digits));
    println!("{:?}", parse_now("405").map(|b| b.digits));
    println!("{:?}", checked("1203").map(|b| b.digits));
    println!("{:?}", checked("12x").map(|b| b.digits));
    let w = words("the quick fox").unwrap();
    println!("{:?} {:?} {:?}", w.all, w.lengths, w.first);
    println!("{}", words("  ").is_none());
    let i = index("a bb cc d").unwrap();
    let mut seen: Vec<_> = i.seen.iter().collect();
    seen.sort();
    println!("{:?} {:?}", i.by_len, seen);
    println!("{:?} {:?}", all_digits("123"), all_digits("1x3"));
}
