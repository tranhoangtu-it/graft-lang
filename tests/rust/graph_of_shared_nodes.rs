use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::rc::{Rc, Weak};

#[derive(Debug)]
struct TreeNode {
    val: i32,
    children: RefCell<Vec<Rc<TreeNode>>>,
    parent: RefCell<Weak<TreeNode>>,
}

impl TreeNode {
    fn new(val: i32) -> Rc<TreeNode> {
        Rc::new(TreeNode { val, children: RefCell::new(vec![]), parent: RefCell::new(Weak::new()) })
    }
    fn add_child(parent: &Rc<TreeNode>, child: Rc<TreeNode>) {
        *child.parent.borrow_mut() = Rc::downgrade(parent);
        parent.children.borrow_mut().push(child);
    }
    fn sum(&self) -> i32 {
        self.val + self.children.borrow().iter().map(|c| c.sum()).sum::<i32>()
    }
}

type NodeRef = Rc<RefCell<GraphNode>>;

struct GraphNode {
    id: u32,
    edges: Vec<NodeRef>,
}

fn bfs(start: &NodeRef) -> Vec<u32> {
    let mut seen = HashSet::new();
    let mut order = Vec::new();
    let mut queue = VecDeque::new();
    queue.push_back(Rc::clone(start));
    seen.insert(start.borrow().id);
    while let Some(node) = queue.pop_front() {
        order.push(node.borrow().id);
        for next in node.borrow().edges.iter() {
            if seen.insert(next.borrow().id) {
                queue.push_back(Rc::clone(next));
            }
        }
    }
    order
}

fn main() {
    let leaf = TreeNode::new(3);
    println!("leaf parent = {:?}", leaf.parent.borrow().upgrade().map(|p| p.val));
    let branch = TreeNode::new(5);
    TreeNode::add_child(&branch, Rc::clone(&leaf));
    TreeNode::add_child(&branch, TreeNode::new(7));
    println!("leaf parent = {:?}", leaf.parent.borrow().upgrade().map(|p| p.val));
    println!("sum = {}", branch.sum());
    println!("strong = {} weak = {}", Rc::strong_count(&branch), Rc::weak_count(&branch));

    let nodes: Vec<NodeRef> = (0..5).map(|id| Rc::new(RefCell::new(GraphNode { id, edges: vec![] }))).collect();
    for (a, b) in [(0, 1), (0, 2), (1, 3), (2, 3), (3, 4), (4, 0)] {
        nodes[a].borrow_mut().edges.push(Rc::clone(&nodes[b]));
    }
    println!("{:?}", bfs(&nodes[0]));
    nodes[3].borrow_mut().id = 33;
    println!("{:?}", bfs(&nodes[0]));
    let shared = Rc::new(RefCell::new(vec![1, 2, 3]));
    let other = Rc::clone(&shared);
    other.borrow_mut().push(4);
    println!("{:?} {}", shared.borrow(), Rc::ptr_eq(&shared, &other));
}
