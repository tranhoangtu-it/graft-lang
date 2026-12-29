#[derive(Debug, Default)]
struct Node { key: i32, value: String, left: Option<Box<Node>>, right: Option<Box<Node>> }
#[derive(Debug)]
struct ListNode { val: i32, next: Option<Box<ListNode>> }
struct Tree { root: Option<Box<Node>>, size: usize }
impl Tree {
    fn insert(&mut self, key: i32, value: &str) -> bool {
        let mut cur = &mut self.root;
        while let Some(node) = cur {
            if key == node.key { node.value = value.to_string(); return false; }
            cur = if key < node.key { &mut node.left } else { &mut node.right };
        }
        *cur = Some(Box::new(Node { key, value: value.to_string(), left: None, right: None }));
        self.size += 1;
        true
    }
    fn get(&self, key: i32) -> Option<&str> {
        let mut cur = &self.root;
        while let Some(node) = cur {
            match key.cmp(&node.key) {
                std::cmp::Ordering::Less => cur = &node.left,
                std::cmp::Ordering::Greater => cur = &node.right,
                std::cmp::Ordering::Equal => return Some(&node.value),
            }
        }
        None
    }
    fn min(&self) -> Option<i32> { let mut cur = self.root.as_ref()?; while let Some(l) = cur.left.as_ref() { cur = l; } Some(cur.key) }
    fn depth(node: &Option<Box<Node>>) -> usize { match node { None => 0, Some(n) => 1 + Tree::depth(&n.left).max(Tree::depth(&n.right)) } }
    fn in_order(&self) -> Vec<i32> { fn go(n: &Option<Box<Node>>, out: &mut Vec<i32>) { if let Some(b) = n { go(&b.left, out); out.push(b.key); go(&b.right, out); } } let mut out = vec![]; go(&self.root, &mut out); out }
    fn leftmost(node: &mut Box<Node>) -> &mut Box<Node> { if node.left.is_some() { Tree::leftmost(node.left.as_mut().unwrap()) } else { node } }
}
fn push_back(head: &mut Option<Box<ListNode>>, val: i32) {
    let mut tail = head;
    while let Some(node) = tail { tail = &mut node.next; }
    *tail = Some(Box::new(ListNode { val, next: None }));
}
fn build(v: &[i32]) -> Option<Box<ListNode>> { let mut head = None; for &x in v.iter().rev() { head = Some(Box::new(ListNode { val: x, next: head })); } head }
fn to_vec(head: &Option<Box<ListNode>>) -> Vec<i32> { let mut v = Vec::new(); let mut cur = head; while let Some(n) = cur { v.push(n.val); cur = &n.next; } v }
fn sum(head: &Option<Box<ListNode>>) -> i32 { let mut s = 0; let mut cur = head.as_ref(); while let Some(n) = cur { s += n.val; cur = n.next.as_ref(); } s }
fn reverse(head: Option<Box<ListNode>>) -> Option<Box<ListNode>> { let mut prev = None; let mut cur = head; while let Some(mut n) = cur { cur = n.next.take(); n.next = prev; prev = Some(n); } prev }
fn merge(a: Option<Box<ListNode>>, b: Option<Box<ListNode>>) -> Option<Box<ListNode>> {
    match (a, b) { (None, r) => r, (l, None) => l, (Some(mut l), Some(mut r)) => if l.val <= r.val { l.next = merge(l.next.take(), Some(r)); Some(l) } else { r.next = merge(Some(l), r.next.take()); Some(r) } }
}
fn remove(head: &mut Option<Box<ListNode>>, val: i32) { let mut cur = head; loop { match cur { None => break, Some(node) if node.val == val => { *cur = node.next.take(); } Some(node) => { cur = &mut node.next; } } } }
fn add_all(head: &mut Option<Box<ListNode>>, d: i32) { let mut cur = head.as_mut(); while let Some(n) = cur { n.val += d; cur = n.next.as_mut(); } }
fn main() {
    let mut t = Tree { root: None, size: 0 };
    for (k, v) in [(5, "five"), (2, "two"), (8, "eight"), (1, "one"), (9, "nine"), (2, "zwei")] { println!("{} {}", k, t.insert(k, v)); }
    println!("{:?} {:?} {:?} {}", t.get(2), t.get(9), t.get(7), t.size);
    println!("{:?} {} {:?}", t.min(), Tree::depth(&t.root), t.in_order());
    if let Some(root) = t.root.as_mut() { Tree::leftmost(root).value.push_str("!!"); }
    println!("{:?}", t.get(1));
    let mut l = build(&[1, 2, 3]);
    push_back(&mut l, 4); push_back(&mut l, 2);
    println!("{:?} {}", to_vec(&l), sum(&l));
    add_all(&mut l, 1);
    remove(&mut l, 3);
    println!("{:?}", to_vec(&l));
    let r = reverse(l);
    println!("{:?}", to_vec(&r));
    println!("{:?}", to_vec(&merge(build(&[1, 4, 6]), build(&[2, 3, 7, 8]))));
    let long = build(&(0..3000).collect::<Vec<i32>>());
    println!("{}", sum(&long));
}
