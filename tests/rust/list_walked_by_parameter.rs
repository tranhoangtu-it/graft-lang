struct ListNode {
    val: i32,
    next: Option<Box<ListNode>>,
}

fn to_vec(mut cur: &Option<Box<ListNode>>) -> Vec<i32> {
    let mut out = Vec::new();
    while let Some(n) = cur {
        out.push(n.val);
        cur = &n.next;
    }
    out
}

fn main() {
    let list = Some(Box::new(ListNode { val: 1, next: Some(Box::new(ListNode { val: 2, next: None })) }));
    println!("{:?}", to_vec(&list));
    println!("{:?}", to_vec(&list));
    println!("{}", list.is_some());
}
