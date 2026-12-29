#[derive(Debug, Clone)]
struct Node<T> { value: T, prev: Option<usize>, next: Option<usize> }
#[derive(Debug, Default)]
struct List<T> { nodes: Vec<Option<Node<T>>>, head: Option<usize>, tail: Option<usize>, free: Vec<usize>, len: usize }
impl<T: Clone + std::fmt::Debug> List<T> {
    fn new() -> Self { List { nodes: Vec::new(), head: None, tail: None, free: Vec::new(), len: 0 } }
    fn alloc(&mut self, node: Node<T>) -> usize { if let Some(i) = self.free.pop() { self.nodes[i] = Some(node); i } else { self.nodes.push(Some(node)); self.nodes.len() - 1 } }
    fn push_back(&mut self, value: T) -> usize {
        let i = self.alloc(Node { value, prev: self.tail, next: None });
        match self.tail { Some(t) => self.nodes[t].as_mut().unwrap().next = Some(i), None => self.head = Some(i) }
        self.tail = Some(i); self.len += 1; i
    }
    fn remove(&mut self, i: usize) -> Option<T> {
        let node = self.nodes.get_mut(i)?.take()?;
        match node.prev { Some(p) => self.nodes[p].as_mut().unwrap().next = node.next, None => self.head = node.next }
        match node.next { Some(n) => { if let Some(x) = self.nodes[n].as_mut() { x.prev = node.prev; } } None => self.tail = node.prev }
        self.free.push(i); self.len -= 1;
        Some(node.value)
    }
    fn iter(&self) -> ListIter<'_, T> { ListIter { list: self, at: self.head } }
}
struct ListIter<'a, T> { list: &'a List<T>, at: Option<usize> }
impl<'a, T> Iterator for ListIter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> { let n = self.list.nodes[self.at?].as_ref()?; self.at = n.next; Some(&n.value) }
}
fn main() {
    let mut l = List::new();
    let ids: Vec<usize> = ["a", "b", "c", "d"].iter().map(|s| l.push_back(s.to_string())).collect();
    println!("{:?}", l.remove(ids[1]));
    println!("{:?} {:?}", l.remove(ids[1]), l.len);
    l.push_back("e".to_string());
    println!("{:?} {:?}", l.iter().collect::<Vec<_>>(), l.iter().map(|s| s.len()).sum::<usize>());
    l.remove(ids[0]);
    println!("{:?} {:?} {:?}", l.head, l.tail, l.nodes.len());
}
