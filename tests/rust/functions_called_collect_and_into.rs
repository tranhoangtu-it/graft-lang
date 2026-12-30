// Functions of the program that bear the names of what Rust's values have: called without a dot
// they are those of the program, and with a dot those of the value.
use std::collections::BTreeSet;

#[derive(Default)]
struct Node {
    word: Option<String>,
    kids: Vec<(char, Node)>,
}

fn insert(node: &mut Node, word: &str) {
    let mut at = node;
    for c in word.chars() {
        let i = match at.kids.iter().position(|(k, _)| *k == c) {
            Some(i) => i,
            None => {
                at.kids.push((c, Node::default()));
                at.kids.len() - 1
            }
        };
        at = &mut at.kids[i].1;
    }
    at.word = Some(word.to_string());
}

fn collect(node: &Node, out: &mut Vec<String>) {
    if let Some(word) = &node.word {
        out.push(word.clone());
    }
    for (_, kid) in &node.kids {
        collect(kid, out);
    }
}

fn into(n: i32) -> String {
    format!("<{}>", n)
}

fn iter_mut(list: &mut Vec<i32>) {
    for x in list.iter_mut() {
        *x += 1;
    }
}

fn main() {
    let mut root = Node::default();
    for word in ["to", "tea", "ten", "in"] {
        insert(&mut root, word);
    }
    let mut words = Vec::new();
    collect(&root, &mut words);
    println!("{:?}", words);
    let lengths: Vec<usize> = words.iter().map(|w| w.len()).collect();
    let sorted = words.into_iter().collect::<BTreeSet<String>>();
    println!("{:?} {:?}", lengths, sorted);

    let text: String = "a".into();
    println!("{} {}", into(3), text);
    let all: Vec<String> = (1..4).map(into).collect();
    println!("{:?}", all);

    let mut numbers = vec![1, 2];
    iter_mut(&mut numbers);
    numbers.iter_mut().for_each(|x| *x *= 2);
    println!("{:?}", numbers);
}
