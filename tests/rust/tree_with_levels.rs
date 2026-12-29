use std::cmp::Ordering;
use std::collections::VecDeque;

#[derive(Debug, Default)]
struct Tree<K, V> {
    root: Option<Box<Node<K, V>>>,
    size: usize,
}

#[derive(Debug)]
struct Node<K, V> {
    key: K,
    value: V,
    left: Option<Box<Node<K, V>>>,
    right: Option<Box<Node<K, V>>>,
}

impl<K: Ord + Clone, V: Clone> Node<K, V> {
    fn new(key: K, value: V) -> Self { Node { key, value, left: None, right: None } }
}

impl<K: Ord + Clone, V: Clone> Tree<K, V> {
    fn new() -> Self { Tree { root: None, size: 0 } }

    fn insert(&mut self, key: K, value: V) -> Option<V> {
        let mut current = &mut self.root;
        while let Some(node) = current {
            match key.cmp(&node.key) {
                Ordering::Less => current = &mut node.left,
                Ordering::Greater => current = &mut node.right,
                Ordering::Equal => return Some(std::mem::replace(&mut node.value, value)),
            }
        }
        *current = Some(Box::new(Node::new(key, value)));
        self.size += 1;
        None
    }

    fn get(&self, key: &K) -> Option<&V> {
        let mut current = self.root.as_ref();
        while let Some(node) = current {
            current = match key.cmp(&node.key) {
                Ordering::Less => node.left.as_ref(),
                Ordering::Greater => node.right.as_ref(),
                Ordering::Equal => return Some(&node.value),
            };
        }
        None
    }

    fn height(&self) -> usize {
        fn go<K, V>(node: &Option<Box<Node<K, V>>>) -> usize {
            match node {
                None => 0,
                Some(n) => 1 + go(&n.left).max(go(&n.right)),
            }
        }
        go(&self.root)
    }

    fn in_order(&self) -> Vec<(K, V)> {
        let mut out = Vec::with_capacity(self.size);
        Self::walk(self.root.as_deref(), &mut out);
        out
    }

    fn walk(node: Option<&Node<K, V>>, out: &mut Vec<(K, V)>) {
        if let Some(n) = node {
            Self::walk(n.left.as_deref(), out);
            out.push((n.key.clone(), n.value.clone()));
            Self::walk(n.right.as_deref(), out);
        }
    }

    fn levels(&self) -> Vec<Vec<K>> {
        let mut result = vec![];
        let mut queue = VecDeque::new();
        if let Some(root) = &self.root { queue.push_back(root); }
        while !queue.is_empty() {
            let mut level = Vec::new();
            for _ in 0..queue.len() {
                let node = queue.pop_front().unwrap();
                level.push(node.key.clone());
                if let Some(l) = &node.left { queue.push_back(l); }
                if let Some(r) = &node.right { queue.push_back(r); }
            }
            result.push(level);
        }
        result
    }
}

fn main() {
    let mut t: Tree<i32, &str> = Tree::new();
    for (k, v) in [(50, "fifty"), (30, "thirty"), (70, "seventy"), (20, "twenty"), (40, "forty"), (60, "sixty")] {
        t.insert(k, v);
    }
    println!("{:?}", t.insert(40, "FORTY"));
    println!("{:?} {:?}", t.get(&40), t.get(&41));
    println!("size {} height {}", t.size, t.height());
    println!("{:?}", t.in_order());
    println!("{:?}", t.levels());
    let mut small = Tree::new();
    small.insert("b".to_string(), 1.5);
    small.insert("a".to_string(), 2.0);
    println!("{:#?}", small);
}
