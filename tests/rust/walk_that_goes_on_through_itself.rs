// A walk through a tree or a list whose variable gets its next place by way of itself, after
// what the pattern found was looked at.
#[derive(Debug)]
struct Node {
    key: i32,
    left: Option<Box<Node>>,
    right: Option<Box<Node>>,
}

type Link = Option<Box<Node>>;

fn insert(root: &mut Link, key: i32) {
    let mut at = root;
    while let Some(node) = at {
        at = if key < node.key { &mut node.left } else { &mut node.right };
    }
    *at = Some(Box::new(Node { key, left: None, right: None }));
}

fn pop_least(root: &mut Link) -> Option<i32> {
    let mut at = root;
    while at.as_ref()?.left.is_some() {
        at = &mut at.as_mut().unwrap().left;
    }
    let node = at.take()?;
    *at = node.right;
    Some(node.key)
}

fn remove(root: &mut Link, key: i32) -> bool {
    let mut at = root;
    while let Some(node) = at {
        if node.key == key {
            break;
        }
        at = if key < node.key {
            &mut at.as_mut().unwrap().left
        } else {
            &mut at.as_mut().unwrap().right
        };
    }
    match at.take() {
        None => false,
        Some(mut node) => {
            *at = match (node.left.take(), node.right.take()) {
                (None, None) => None,
                (Some(one), None) | (None, Some(one)) => Some(one),
                (Some(left), Some(right)) => {
                    let mut right = Some(right);
                    let key = pop_least(&mut right).unwrap();
                    Some(Box::new(Node { key, left: Some(left), right }))
                }
            };
            true
        }
    }
}

fn walk(link: &Link, out: &mut Vec<i32>) {
    if let Some(node) = link {
        walk(&node.left, out);
        out.push(node.key);
        walk(&node.right, out);
    }
}

fn keys(link: &Link) -> Vec<i32> {
    let mut out = vec![];
    walk(link, &mut out);
    out
}

struct Item {
    value: i32,
    next: Option<Box<Item>>,
}

/// Goes on while the value is small, and changes the one it stops at.
fn double_first_large(list: &mut Option<Box<Item>>, limit: i32) {
    let mut at = list;
    while let Some(item) = at {
        if item.value >= limit {
            item.value *= 2;
            return;
        }
        let far = item.value + 1 < limit;
        at = match far {
            true => &mut at.as_mut().unwrap().next,
            false => &mut at.as_mut().unwrap().next,
        };
    }
}

fn main() {
    let mut tree = None;
    for key in [5, 2, 8, 1, 3, 7, 9, 6] {
        insert(&mut tree, key);
    }
    println!("{:?}", keys(&tree));
    println!("{} {}", remove(&mut tree, 5), remove(&mut tree, 4));
    println!("{:?}", keys(&tree));
    println!("{:?} {:?}", pop_least(&mut tree), tree.as_ref().map(|n| n.key));
    println!("{} {:?}", remove(&mut tree, 9), keys(&tree));

    let mut list = None;
    for value in [4, 9, 2, 1] {
        list = Some(Box::new(Item { value, next: list }));
    }
    double_first_large(&mut list, 5);
    double_first_large(&mut list, 50);
    let mut at = &list;
    while let Some(item) = at {
        println!("{}", item.value);
        at = &item.next;
    }
}
