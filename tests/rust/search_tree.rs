#[derive(Debug)]
struct Node {
    key: i32,
    value: String,
    left: Option<Box<Node>>,
    right: Option<Box<Node>>,
}

impl Node {
    fn new(key: i32, value: &str) -> Self {
        Node { key, value: value.to_string(), left: None, right: None }
    }
}

#[derive(Debug, Default)]
struct Bst {
    root: Option<Box<Node>>,
    size: usize,
}

impl Bst {
    fn new() -> Self {
        Self::default()
    }

    fn insert(&mut self, key: i32, value: &str) {
        let mut cur = &mut self.root;
        while let Some(node) = cur {
            if key == node.key {
                node.value = value.to_string();
                return;
            }
            cur = if key < node.key { &mut node.left } else { &mut node.right };
        }
        *cur = Some(Box::new(Node::new(key, value)));
        self.size += 1;
    }

    fn get(&self, key: i32) -> Option<&String> {
        let mut cur = &self.root;
        while let Some(node) = cur {
            if key == node.key {
                return Some(&node.value);
            }
            cur = if key < node.key { &node.left } else { &node.right };
        }
        None
    }

    fn get_mut(&mut self, key: i32) -> Option<&mut String> {
        let mut cur = self.root.as_mut();
        while let Some(node) = cur {
            if key == node.key {
                return Some(&mut node.value);
            }
            cur = if key < node.key { node.left.as_mut() } else { node.right.as_mut() };
        }
        None
    }

    fn height(node: &Option<Box<Node>>) -> usize {
        match node {
            None => 0,
            Some(n) => 1 + Self::height(&n.left).max(Self::height(&n.right)),
        }
    }

    fn in_order(&self) -> Vec<i32> {
        fn walk(node: &Option<Box<Node>>, out: &mut Vec<i32>) {
            if let Some(n) = node {
                walk(&n.left, out);
                out.push(n.key);
                walk(&n.right, out);
            }
        }
        let mut out = Vec::new();
        walk(&self.root, &mut out);
        out
    }

    fn min(&self) -> Option<i32> {
        let mut node = self.root.as_ref()?;
        while let Some(left) = node.left.as_ref() {
            node = left;
        }
        Some(node.key)
    }

    fn remove(&mut self, key: i32) -> bool {
        fn take_min(node: &mut Option<Box<Node>>) -> Option<Box<Node>> {
            if node.as_ref()?.left.is_some() {
                take_min(&mut node.as_mut().unwrap().left)
            } else {
                let mut taken = node.take()?;
                *node = taken.right.take();
                Some(taken)
            }
        }
        fn go(node: &mut Option<Box<Node>>, key: i32) -> bool {
            match node {
                None => false,
                Some(n) if key < n.key => go(&mut n.left, key),
                Some(n) if key > n.key => go(&mut n.right, key),
                Some(n) => {
                    match (n.left.take(), n.right.take()) {
                        (None, None) => *node = None,
                        (Some(c), None) | (None, Some(c)) => *node = Some(c),
                        (Some(l), Some(r)) => {
                            let mut right = Some(r);
                            let mut min = take_min(&mut right).unwrap();
                            min.left = Some(l);
                            min.right = right;
                            *node = Some(min);
                        }
                    }
                    true
                }
            }
        }
        let removed = go(&mut self.root, key);
        if removed {
            self.size -= 1;
        }
        removed
    }
}

fn main() {
    let mut t = Bst::new();
    for (k, v) in [(50, "fifty"), (30, "thirty"), (70, "seventy"), (20, "twenty"), (40, "forty"), (60, "sixty"), (80, "eighty")] {
        t.insert(k, v);
    }
    println!("{:?} size {} height {}", t.in_order(), t.size, Bst::height(&t.root));
    println!("{:?} {:?}", t.get(40), t.get(45));
    if let Some(v) = t.get_mut(40) {
        v.push_str("!!");
    }
    println!("{:?}", t.get(40));
    t.insert(40, "again");
    println!("{:?} {}", t.get(40), t.size);
    println!("{:?}", t.min());
    for k in [20, 50, 99, 70] {
        println!("remove {} -> {} {:?}", k, t.remove(k), t.in_order());
    }
    println!("{:?}", t.root.as_ref().map(|n| n.key));
}