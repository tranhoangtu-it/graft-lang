use std::collections::{BTreeMap, HashMap};
#[derive(Default, Debug)]
struct Trie {
    kids: BTreeMap<char, Trie>,
    end: bool,
    count: usize,
}
impl Trie {
    fn insert(&mut self, word: &str) {
        let mut node = self;
        for c in word.chars() {
            node = node.kids.entry(c).or_default();
            node.count += 1;
        }
        node.end = true;
    }
    fn has(&self, word: &str) -> bool {
        let mut node = self;
        for c in word.chars() {
            match node.kids.get(&c) {
                Some(n) => node = n,
                None => return false,
            }
        }
        node.end
    }
    fn words(&self, prefix: &mut String, out: &mut Vec<String>) {
        if self.end {
            out.push(prefix.clone());
        }
        for (c, n) in &self.kids {
            prefix.push(*c);
            n.words(prefix, out);
            prefix.pop();
        }
    }
}
#[derive(Default, Debug)]
struct Dir {
    files: Vec<(String, u64)>,
    dirs: HashMap<String, Dir>,
}
impl Dir {
    fn add(&mut self, path: &[&str], size: u64) {
        match path {
            [name] => self.files.push((name.to_string(), size)),
            [first, rest @ ..] => self
                .dirs
                .entry(first.to_string())
                .or_default()
                .add(rest, size),
            [] => {}
        }
    }
    fn total(&self) -> u64 {
        self.files.iter().map(|f| f.1).sum::<u64>()
            + self.dirs.values().map(|d| d.total()).sum::<u64>()
    }
}
#[derive(Default, Debug)]
struct Node {
    value: i32,
    next: Option<Box<Node>>,
    kids: Vec<Node>,
}
fn main() {
    let mut t = Trie::default();
    for w in ["tea", "ten", "to", "inn", "in"] {
        t.insert(w);
    }
    let mut out = vec![];
    t.words(&mut String::new(), &mut out);
    println!(
        "{:?} {} {} {}",
        out,
        t.has("ten"),
        t.has("te"),
        t.kids[&'t'].count
    );
    let mut d = Dir::default();
    d.add(&["a", "b", "x.txt"], 10);
    d.add(&["a", "y.txt"], 5);
    d.add(&["z.txt"], 1);
    println!("{} {}", d.total(), d.dirs["a"].dirs["b"].files.len());
    let n = Node::default();
    let m = Node {
        value: 2,
        next: Some(Box::new(Node::default())),
        ..Default::default()
    };
    println!("{:?} {}", n, m.next.unwrap().value + m.value);
}
