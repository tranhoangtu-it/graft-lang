use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
type Link = Rc<RefCell<TreeNode>>;
#[derive(Debug)]
struct TreeNode { name: String, size: u64, parent: Option<Weak<RefCell<TreeNode>>>, children: Vec<Link> }
impl TreeNode {
    fn new(name: &str, size: u64) -> Link { Rc::new(RefCell::new(TreeNode { name: name.to_string(), size, parent: None, children: Vec::new() })) }
    fn add(parent: &Link, child: Link) { child.borrow_mut().parent = Some(Rc::downgrade(parent)); parent.borrow_mut().children.push(child); }
    fn total(node: &Link) -> u64 { let n = node.borrow(); n.size + n.children.iter().map(|c| TreeNode::total(c)).sum::<u64>() }
    fn path(node: &Link) -> String {
        let mut parts = vec![node.borrow().name.clone()];
        let mut cur = node.borrow().parent.as_ref().and_then(|p| p.upgrade());
        while let Some(p) = cur { parts.push(p.borrow().name.clone()); cur = p.borrow().parent.as_ref().and_then(|p| p.upgrade()); }
        parts.reverse();
        parts.join("/")
    }
}
trait Visitor { fn visit(&mut self, node: &TreeNode, depth: usize); }
struct Printer { out: Vec<String> }
struct Largest { best: Option<(String, u64)> }
impl Visitor for Printer { fn visit(&mut self, node: &TreeNode, depth: usize) { self.out.push(format!("{}{} ({})", "  ".repeat(depth), node.name, node.size)); } }
impl Visitor for Largest { fn visit(&mut self, node: &TreeNode, _depth: usize) { if self.best.as_ref().map_or(true, |(_, s)| node.size > *s) { self.best = Some((node.name.clone(), node.size)); } } }
fn walk(node: &Link, v: &mut dyn Visitor, depth: usize) { v.visit(&node.borrow(), depth); for c in &node.borrow().children { walk(c, v, depth + 1); } }
fn main() {
    let root = TreeNode::new("root", 1);
    let usr = TreeNode::new("usr", 10);
    let bin = TreeNode::new("bin", 300);
    TreeNode::add(&root, usr.clone());
    TreeNode::add(&usr, bin.clone());
    TreeNode::add(&root, TreeNode::new("etc", 50));
    println!("{} {}", TreeNode::total(&root), TreeNode::path(&bin));
    let mut p = Printer { out: vec![] }; walk(&root, &mut p, 0); println!("{}", p.out.join("\n"));
    let mut l = Largest { best: None }; walk(&root, &mut l, 0); println!("{:?}", l.best);
    println!("{} {}", Rc::strong_count(&usr), Rc::weak_count(&usr));
    let mut index: HashMap<String, Link> = HashMap::new();
    index.insert(TreeNode::path(&bin), Rc::clone(&bin));
    if let Some(n) = index.get("root/usr/bin") { n.borrow_mut().size = 5; }
    println!("{}", TreeNode::total(&root));
    drop(root); println!("{}", bin.borrow().parent.as_ref().unwrap().upgrade().is_some());
}