struct Node {
    val: i32,
    next: Option<Box<Node>>,
}

fn last_val(mut cur: &Node) -> i32 {
    while let Some(n) = &cur.next {
        cur = n;
    }
    cur.val
}

fn sum_from(mut cur: &Node) -> i32 {
    let mut total = cur.val;
    while let Some(n) = cur.next.as_ref() {
        total += n.val;
        cur = n;
    }
    total
}

fn pick_name<'a>(mut best: &'a String, others: &'a [String]) -> &'a String {
    for o in others {
        if o.len() > best.len() {
            best = o;
        }
    }
    best
}

fn main() {
    let list = Node { val: 1, next: Some(Box::new(Node { val: 2, next: Some(Box::new(Node { val: 3, next: None })) })) };
    println!("{} {}", last_val(&list), last_val(&list));
    println!("{} {}", sum_from(&list), sum_from(&list));
    println!("{} {}", list.val, list.next.is_some());
    let first = String::from("ab");
    let others = vec![String::from("abcd"), String::from("abc")];
    println!("{} {} {:?}", pick_name(&first, &others), first, others);
}
