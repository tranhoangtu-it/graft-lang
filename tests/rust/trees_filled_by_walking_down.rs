use std::fmt;

// A walk down to the place where something belongs, and `*at = ..` there: in a file with
// formatting of its own, with values of any type, by `while let` and `while`.
#[derive(Debug, Clone)]
struct Node<T> {
    val: T,
    left: Option<Box<Node<T>>>,
    right: Option<Box<Node<T>>>,
}

#[derive(Debug, Default)]
struct Tree<T> {
    root: Option<Box<Node<T>>>,
    size: usize,
}

impl<T: PartialOrd + Clone> Tree<T> {
    fn new() -> Self {
        Tree {
            root: None,
            size: 0,
        }
    }

    fn insert(&mut self, v: T) -> bool {
        let mut cur = &mut self.root;
        while let Some(node) = cur {
            if v == node.val {
                return false;
            }
            cur = if v < node.val {
                &mut node.left
            } else {
                &mut node.right
            };
        }
        *cur = Some(Box::new(Node {
            val: v,
            left: None,
            right: None,
        }));
        self.size += 1;
        true
    }

    fn contains(&self, v: &T) -> bool {
        let mut cur = &self.root;
        while let Some(node) = cur {
            if *v == node.val {
                return true;
            }
            cur = if *v < node.val {
                &node.left
            } else {
                &node.right
            };
        }
        false
    }

    fn least(&self) -> Option<&T> {
        let mut cur = self.root.as_ref()?;
        while let Some(next) = &cur.left {
            cur = next;
        }
        Some(&cur.val)
    }

    fn take_least(&mut self) -> Option<T> {
        let mut cur = &mut self.root;
        while cur.as_ref()?.left.is_some() {
            cur = &mut cur.as_mut()?.left;
        }
        let node = cur.take()?;
        *cur = node.right;
        self.size -= 1;
        Some(node.val)
    }

    fn walk(n: &Option<Box<Node<T>>>, out: &mut Vec<T>) {
        if let Some(b) = n {
            Self::walk(&b.left, out);
            out.push(b.val.clone());
            Self::walk(&b.right, out);
        }
    }
}

impl<T: fmt::Display + PartialOrd + Clone> fmt::Display for Tree<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut all = Vec::new();
        Self::walk(&self.root, &mut all);
        write!(f, "{{")?;
        for (i, v) in all.iter().enumerate() {
            write!(f, "{}{}", if i > 0 { ", " } else { "" }, v)?;
        }
        write!(f, "}}")
    }
}

fn main() {
    let mut t = Tree::new();
    for v in [5, 2, 8, 1, 9, 3, 5, 7] {
        print!("{} ", t.insert(v));
    }
    println!("{} {}", t.size, t);
    t.insert(6);
    t.insert(6);
    println!(
        "{} {} {} {:?}",
        t,
        t.contains(&7),
        t.contains(&4),
        t.least()
    );
    while let Some(v) = t.take_least() {
        print!("{} ", v);
        if t.size == 3 {
            break;
        }
    }
    println!("{} {:?}", t, t);
    let mut words = Tree::new();
    for w in "the quick brown fox jumps over the lazy dog".split(' ') {
        words.insert(w.to_string());
    }
    println!("{} {}", words, words.size);
}
