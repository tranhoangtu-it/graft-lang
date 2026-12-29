#[derive(Debug, Clone, Default)] struct Node { v: i32, kids: Vec<Node> }
impl Node { fn depth(&self) -> usize { 1 + self.kids.iter().map(Node::depth).max().unwrap_or(0) } fn add(&mut self, path: &[usize], v: i32) -> Option<&mut Node> { let mut at = self; for &i in path { at = at.kids.get_mut(i)?; } at.kids.push(Node { v, ..Default::default() }); at.kids.last_mut() } fn walk(&self, f: &mut impl FnMut(&Node, usize), d: usize) { f(self, d); for k in &self.kids { k.walk(f, d + 1); } } }
#[derive(Debug)] enum Tree { Leaf, Node(Box<Tree>, i32, Box<Tree>) }
impl Tree { fn insert(self, x: i32) -> Tree { match self { Tree::Leaf => Tree::Node(Box::new(Tree::Leaf), x, Box::new(Tree::Leaf)), Tree::Node(l, v, r) if x < v => Tree::Node(Box::new(l.insert(x)), v, r), Tree::Node(l, v, r) => Tree::Node(l, v, Box::new(r.insert(x))) } } fn list(&self, out: &mut Vec<i32>) { if let Tree::Node(l, v, r) = self { l.list(out); out.push(*v); r.list(out); } } }
fn swap_ends(v: &mut [String]) { let n = v.len(); if n > 1 { v.swap(0, n - 1); } if let Some(f) = v.first_mut() { f.push('!'); } }
fn take_max(v: &mut Vec<i32>) -> Option<i32> { let (i, _) = v.iter().enumerate().max_by_key(|&(_, x)| *x)?; Some(v.remove(i)) }
fn main() {
    let mut n = Node { v: 1, kids: vec![] }; n.add(&[], 2).unwrap().v += 10; n.add(&[0], 3); println!("{:?} {}", n.add(&[4], 9).is_none(), n.depth()); let copy = n.clone(); n.kids[0].v = 0; println!("{:?}\n{:?}", n, copy);
    let mut sum = 0; let mut deep = 0; n.walk(&mut |x, d| { sum += x.v; deep = deep.max(d); }, 0); println!("{} {}", sum, deep);
    let mut t = Tree::Leaf; for x in [5, 2, 8, 1] { t = t.insert(x); } let mut o = vec![]; t.list(&mut o); println!("{:?}", o);
    let mut w: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect(); swap_ends(&mut w[..]); println!("{:?}", w); let mut v = vec![4, 9, 2]; println!("{:?} {:?}", take_max(&mut v), v);
    let mut a = [1, 2, 3]; let b = a; a[0] = 7; println!("{:?} {:?}", a, b); let mut g = vec![vec![0; 2]; 2]; let row = g[0].clone(); g[0][1] = 5; println!("{:?} {:?}", g, row); let s1 = String::from("x"); let s2 = s1.clone() + "y"; println!("{s1} {s2}");
    let mut opt = Some(3); if let Some(x) = opt.as_mut() { *x += 1; } let old = opt.take(); println!("{:?} {:?} {:?}", opt, old, old.map_or("no".to_string(), |x| x.to_string())); let mut x = 5; { let y = &mut x; *y += 1; } println!("{}", x); let mut p = (1, String::from("q")); p.1.push('z'); let (n1, ref s) = p; println!("{} {}", n1, s); let words = vec!["a", "b"]; let joined = words.iter().fold(String::new(), |mut acc, w| { if !acc.is_empty() { acc.push('-'); } acc.push_str(w); acc }); println!("{}", joined); std::mem::swap(&mut w[0], &mut x.to_string()); println!("{:?}", w);
}
