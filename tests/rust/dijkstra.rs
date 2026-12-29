use std::cmp::Reverse;
use std::collections::BinaryHeap;

struct Graph {
    adj: Vec<Vec<(usize, u64)>>,
}

impl Graph {
    fn new(n: usize) -> Self {
        Graph { adj: vec![Vec::new(); n] }
    }

    fn add_edge(&mut self, a: usize, b: usize, w: u64) {
        self.adj[a].push((b, w));
        self.adj[b].push((a, w));
    }

    fn dijkstra(&self, src: usize) -> (Vec<Option<u64>>, Vec<Option<usize>>) {
        let mut dist: Vec<Option<u64>> = vec![None; self.adj.len()];
        let mut prev = vec![None; self.adj.len()];
        let mut heap = BinaryHeap::new();
        dist[src] = Some(0);
        heap.push(Reverse((0, src)));

        while let Some(Reverse((d, u))) = heap.pop() {
            if dist[u].is_some_and(|best| d > best) {
                continue;
            }
            for &(v, w) in &self.adj[u] {
                let next = d + w;
                if dist[v].map_or(true, |cur| next < cur) {
                    dist[v] = Some(next);
                    prev[v] = Some(u);
                    heap.push(Reverse((next, v)));
                }
            }
        }
        (dist, prev)
    }
}

fn path_to(prev: &[Option<usize>], mut node: usize) -> Vec<usize> {
    let mut path = vec![node];
    while let Some(p) = prev[node] {
        path.push(p);
        node = p;
    }
    path.reverse();
    path
}

fn main() {
    let names = ["Arden", "Bex", "Cove", "Dunn", "Elm", "Ford", "Gale"];
    let roads = [
        (0, 1, 7), (0, 2, 9), (0, 5, 14), (1, 2, 10), (1, 3, 15),
        (2, 3, 11), (2, 5, 2), (3, 4, 6), (4, 5, 9),
    ];
    let mut g = Graph::new(names.len());
    for &(a, b, w) in &roads {
        g.add_edge(a, b, w);
    }

    let (dist, prev) = g.dijkstra(0);
    for (i, d) in dist.iter().enumerate() {
        match d {
            Some(d) => {
                let route: Vec<&str> = path_to(&prev, i).iter().map(|&j| names[j]).collect();
                println!("{:<6} {:>3}  {}", names[i], d, route.join(" -> "));
            }
            None => println!("{:<6} unreachable", names[i]),
        }
    }
}
