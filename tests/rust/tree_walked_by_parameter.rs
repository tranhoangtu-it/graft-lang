struct Tree {
    val: i32,
    left: Option<Box<Tree>>,
    right: Option<Box<Tree>>,
}

fn leaf(val: i32) -> Option<Box<Tree>> {
    Some(Box::new(Tree { val, left: None, right: None }))
}

fn contains(root: &Option<Box<Tree>>, x: i32) -> bool {
    let mut cur = root;
    while let Some(node) = cur {
        if x == node.val {
            return true;
        }
        cur = if x < node.val { &node.left } else { &node.right };
    }
    false
}

fn leftmost(mut t: &Tree) -> i32 {
    while let Some(l) = &t.left {
        t = l;
    }
    t.val
}

fn path_to(mut cur: &Option<Box<Tree>>, x: i32) -> Vec<i32> {
    let mut path = Vec::new();
    while let Some(node) = cur {
        path.push(node.val);
        if x < node.val {
            cur = &node.left;
        } else if x > node.val {
            cur = &node.right;
        } else {
            break;
        }
    }
    path
}

fn main() {
    let root = Some(Box::new(Tree {
        val: 8,
        left: Some(Box::new(Tree { val: 4, left: leaf(2), right: leaf(6) })),
        right: Some(Box::new(Tree { val: 12, left: leaf(10), right: None })),
    }));
    println!("{} {} {}", contains(&root, 6), contains(&root, 7), contains(&root, 10));
    println!("{}", leftmost(root.as_ref().unwrap()));
    println!("{:?} {:?}", path_to(&root, 6), path_to(&root, 11));
    println!("{:?}", path_to(&root, 2));
    println!("{}", root.as_ref().unwrap().val);
}
