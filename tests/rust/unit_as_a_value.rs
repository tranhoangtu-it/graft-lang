// `()` is a value like any other: an argument, what a map has for its keys, what comes over a
// channel.
use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc;
use std::thread;

struct Tree<K, V> {
    root: Option<Box<Node<K, V>>>,
    count: usize,
}

struct Node<K, V> {
    key: K,
    value: V,
    left: Option<Box<Node<K, V>>>,
    right: Option<Box<Node<K, V>>>,
}

impl<K: Ord, V> Tree<K, V> {
    fn new() -> Self {
        Tree { root: None, count: 0 }
    }

    fn insert(&mut self, key: K, value: V) -> Option<V> {
        let mut at = &mut self.root;
        while let Some(node) = at {
            if key == node.key {
                return Some(std::mem::replace(&mut node.value, value));
            }
            at = if key < node.key { &mut node.left } else { &mut node.right };
        }
        *at = Some(Box::new(Node { key, value, left: None, right: None }));
        self.count += 1;
        None
    }
}

fn check(n: i32) -> Result<(), String> {
    if n > 2 {
        return Err(format!("{} is large", n));
    }
    Ok(())
}

fn opt(is_there: bool) -> Option<()> {
    if is_there { Some(()) } else { None }
}

fn both(a: bool, b: bool) -> Option<i32> {
    opt(a)?;
    opt(b)?;
    Some(3)
}

fn say(n: i32) {
    match n {
        0 => (),
        1 => println!("one"),
        _ => if n > 5 { println!("many") } else { () },
    }
}

fn main() {
    let mut tree = Tree::new();
    for i in [3, 1, 2, 3] {
        let before = tree.insert(i, ());
        println!("{:?}", before);
    }
    println!("{}", tree.count);

    let mut seen: HashMap<&str, ()> = HashMap::new();
    for word in ["a", "b", "a"] {
        if seen.insert(word, ()).is_some() {
            println!("again {}", word);
        }
    }
    seen.entry("c").or_insert(());
    println!("{} {}", seen.contains_key("c"), seen.len());
    let mut sorted: BTreeMap<i32, ()> = BTreeMap::new();
    sorted.insert(3, ());
    sorted.insert(1, ());
    println!("{:?} {:?} {:?}", sorted, sorted.get(&1), sorted.get(&2));

    println!("{:?} {:?}", check(1), check(3));
    if let Ok(()) = check(2) {
        println!("fine");
    }
    println!("{:?} {:?} {:?}", opt(true), both(true, false), both(true, true));
    for n in [0, 1, 3, 9] {
        say(n);
    }

    let (ready, wait) = mpsc::channel();
    let worker = thread::spawn(move || {
        ready.send(()).unwrap();
        7
    });
    wait.recv().unwrap();
    println!("{}", worker.join().unwrap());
}
