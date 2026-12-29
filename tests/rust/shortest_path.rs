use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};
use std::cmp::Ordering;

#[derive(Copy, Clone, Eq, PartialEq)]
struct Visit { cost: u32, node: usize }
impl Ord for Visit {
    fn cmp(&self, other: &Self) -> Ordering { other.cost.cmp(&self.cost).then_with(|| self.node.cmp(&other.node)) }
}
impl PartialOrd for Visit { fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) } }

struct Graph { names: Vec<String>, index: HashMap<String, usize>, edges: Vec<Vec<(usize, u32)>> }

impl Graph {
    fn new() -> Self { Self { names: Vec::new(), index: HashMap::new(), edges: Vec::new() } }
    fn node(&mut self, name: &str) -> usize {
        if let Some(&i) = self.index.get(name) { return i; }
        let i = self.names.len();
        self.names.push(name.to_owned());
        self.index.insert(name.to_owned(), i);
        self.edges.push(Vec::new());
        i
    }
    fn connect(&mut self, a: &str, b: &str, cost: u32) -> &mut Self {
        let (a, b) = (self.node(a), self.node(b));
        self.edges[a].push((b, cost));
        self.edges[b].push((a, cost));
        self
    }
    fn neighbours(&self, node: usize) -> impl Iterator<Item = &(usize, u32)> + '_ { self.edges[node].iter() }
    fn shortest(&self, from: &str, to: &str) -> Option<(u32, Vec<&str>)> {
        let start = *self.index.get(from)?;
        let goal = *self.index.get(to)?;
        let mut dist: Vec<Option<u32>> = vec![None; self.names.len()];
        let mut prev = vec![usize::MAX; self.names.len()];
        let mut heap = BinaryHeap::new();
        dist[start] = Some(0);
        heap.push(Visit { cost: 0, node: start });
        while let Some(Visit { cost, node }) = heap.pop() {
            if node == goal {
                let mut path = vec![self.names[goal].as_str()];
                let mut at = goal;
                while prev[at] != usize::MAX { at = prev[at]; path.push(&self.names[at]); }
                path.reverse();
                return Some((cost, path));
            }
            if dist[node].map_or(false, |d| cost > d) { continue; }
            for &(next, w) in self.neighbours(node) {
                let total = cost + w;
                let better = match dist[next] { None => true, Some(d) => total < d };
                if better { dist[next] = Some(total); prev[next] = node; heap.push(Visit { cost: total, node: next }); }
            }
        }
        None
    }
    fn bfs(&self, from: &str) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut queue = VecDeque::new();
        let mut order = Vec::new();
        if let Some(&s) = self.index.get(from) { queue.push_back(s); seen.insert(s); }
        while let Some(n) = queue.pop_front() {
            order.push(self.names[n].clone());
            for (m, _) in &self.edges[n] { if seen.insert(*m) { queue.push_back(*m); } }
        }
        order
    }
}

fn main() {
    let mut g = Graph::new();
    g.connect("a", "b", 7).connect("a", "c", 3).connect("c", "b", 1).connect("b", "d", 2).connect("x", "y", 1);
    match g.shortest("a", "d") {
        Some((cost, path)) => println!("{} via {}", cost, path.join(" -> ")),
        None => println!("no way"),
    }
    println!("{:?}", g.shortest("a", "x"));
    println!("{:?}", g.shortest("a", "nowhere").is_none());
    println!("{:?}", g.bfs("a"));
}
