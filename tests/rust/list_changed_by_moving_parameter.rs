#[derive(Debug)]
struct Node {
    val: i32,
    next: Option<Box<Node>>,
}

fn remove(mut cur: &mut Option<Box<Node>>, val: i32) -> bool {
    loop {
        match cur {
            None => return false,
            Some(node) if node.val == val => {
                *cur = node.next.take();
                return true;
            }
            Some(node) => {
                cur = &mut node.next;
            }
        }
    }
}

fn insert_sorted(mut cur: &mut Option<Box<Node>>, val: i32) {
    while cur.as_ref().map_or(false, |n| n.val < val) {
        cur = &mut cur.as_mut().unwrap().next;
    }
    let rest = cur.take();
    *cur = Some(Box::new(Node { val, next: rest }));
}

fn show(mut cur: &Option<Box<Node>>) -> String {
    let mut s = String::new();
    while let Some(n) = cur {
        s += &format!("{} ", n.val);
        cur = &n.next;
    }
    s
}

fn main() {
    let mut list = None;
    for v in [3, 1, 2, 5] {
        insert_sorted(&mut list, v);
    }
    println!("{}", show(&list));
    println!("{} {}", remove(&mut list, 2), remove(&mut list, 7));
    println!("{}", show(&list));
    println!("{:?}", list);
}
