use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, BTreeSet};
#[derive(Copy, Clone, PartialEq)]
struct State { cost: f64, node: usize }
impl Eq for State {}
impl Ord for State { fn cmp(&self, o: &Self) -> Ordering { o.cost.partial_cmp(&self.cost).unwrap_or(Ordering::Equal).then_with(|| self.node.cmp(&o.node)) } }
impl PartialOrd for State { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
struct Graph { names: Vec<String>, index: HashMap<String, usize>, adj: Vec<Vec<(usize, f64)>> }
impl Graph {
    fn new() -> Self { Graph { names: vec![], index: HashMap::new(), adj: vec![] } }
    fn node(&mut self, name: &str) -> usize {
        if let Some(&i) = self.index.get(name) { return i; }
        let i = self.names.len();
        self.names.push(name.to_string());
        self.index.insert(name.to_string(), i);
        self.adj.push(Vec::new());
        i
    }
    fn edge(&mut self, a: &str, b: &str, w: f64) { let (i, j) = (self.node(a), self.node(b)); self.adj[i].push((j, w)); self.adj[j].push((i, w)); }
    fn shortest(&self, from: &str, to: &str) -> Option<(f64, Vec<&str>)> {
        let (s, t) = (*self.index.get(from)?, *self.index.get(to)?);
        let n = self.names.len();
        let mut dist = vec![f64::INFINITY; n];
        let mut prev: Vec<Option<usize>> = vec![None; n];
        let mut heap = BinaryHeap::new();
        dist[s] = 0.0;
        heap.push(State { cost: 0.0, node: s });
        while let Some(State { cost, node }) = heap.pop() {
            if node == t { break; }
            if cost > dist[node] { continue; }
            for &(next, w) in &self.adj[node] {
                let c = cost + w;
                if c < dist[next] { dist[next] = c; prev[next] = Some(node); heap.push(State { cost: c, node: next }); }
            }
        }
        if dist[t].is_infinite() { return None; }
        let mut path = vec![self.names[t].as_str()];
        let mut cur = t;
        while let Some(p) = prev[cur] { path.push(&self.names[p]); cur = p; }
        path.reverse();
        Some((dist[t], path))
    }
}
fn main() {
    let mut g = Graph::new();
    for (a, b, w) in [("A", "B", 4.0), ("A", "C", 2.0), ("C", "B", 1.5), ("B", "D", 5.0), ("C", "D", 8.25)] { g.edge(a, b, w); }
    g.node("Z");
    println!("{:?}", g.shortest("A", "D"));
    println!("{:?} {:?}", g.shortest("A", "Z"), g.shortest("A", "Q"));
    let set: BTreeSet<_> = g.names.iter().filter(|n| n.as_str() > "B").cloned().collect();
    println!("{:?} {:?}", set, set.range("C".to_string()..).next());
}
