// Compare with rustc: a tree of pairs.
#![allow(unused)]
#[derive(Debug, Clone)] enum Tree<K, V> { Leaf, Node(Box<Tree<K, V>>, (K, V), Box<Tree<K, V>>) }
impl<K: Ord + Clone, V: Clone> Tree<K, V> {
    fn put(self, k: K, v: V) -> Self { match self {
        Tree::Leaf => Tree::Node(Box::new(Tree::Leaf), (k, v), Box::new(Tree::Leaf)),
        Tree::Node(l, (k2, v2), r) if k < k2 => Tree::Node(Box::new(l.put(k, v)), (k2, v2), r),
        Tree::Node(l, (k2, v2), r) if k > k2 => Tree::Node(l, (k2, v2), Box::new(r.put(k, v))),
        Tree::Node(l, _, r) => Tree::Node(l, (k, v), r) } }
    fn get(&self, k: &K) -> Option<&V> { match self { Tree::Leaf => None, Tree::Node(_, (k2, v), _) if k == k2 => Some(v), Tree::Node(l, (k2, _), _) if k < k2 => l.get(k), Tree::Node(.., r) => r.get(k) } }
    fn min(&self) -> Option<&K> { match self { Tree::Node(l, (k, _), _) => l.min().or(Some(k)), Tree::Leaf => None } }
    fn depth(&self) -> usize { if let Tree::Node(l, _, r) = self { 1 + l.depth().max(r.depth()) } else { 0 } }
}
fn main() {
    let mut t = Tree::Leaf;
    for (k, v) in [(5, "five"), (2, "two"), (8, "eight"), (2, "TWO"), (9, "nine")] { t = t.put(k, v.to_string()); }
    println!("{:?} {:?} {:?} {}", t.get(&2), t.get(&7), t.min(), t.depth());
}
