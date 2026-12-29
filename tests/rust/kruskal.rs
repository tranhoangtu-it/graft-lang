struct DisjointSet {
    parent: Vec<usize>,
    size: Vec<usize>,
    sets: usize,
}

impl DisjointSet {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
            size: vec![1; n],
            sets: n,
        }
    }

    fn find(&mut self, x: usize) -> usize {
        let p = self.parent[x];
        if p == x {
            return x;
        }
        let root = self.find(p);
        self.parent[x] = root;
        root
    }

    fn union(&mut self, a: usize, b: usize) -> bool {
        let (mut ra, mut rb) = (self.find(a), self.find(b));
        if ra == rb {
            return false;
        }
        if self.size[ra] < self.size[rb] {
            std::mem::swap(&mut ra, &mut rb);
        }
        self.parent[rb] = ra;
        self.size[ra] += self.size[rb];
        self.sets -= 1;
        true
    }
}

#[derive(Clone, Copy)]
struct Edge {
    u: usize,
    v: usize,
    weight: i32,
}

fn kruskal(n: usize, edges: &[Edge]) -> (Vec<Edge>, usize) {
    let mut sorted = edges.to_vec();
    sorted.sort_by_key(|e| (e.weight, e.u, e.v));
    let mut dsu = DisjointSet::new(n);
    let chosen = sorted.into_iter().filter(|e| dsu.union(e.u, e.v)).collect();
    (chosen, dsu.sets)
}

fn main() {
    let raw = [
        (0, 1, 4), (0, 7, 8), (1, 2, 8), (1, 7, 11), (2, 3, 7), (2, 8, 2),
        (2, 5, 4), (3, 4, 9), (3, 5, 14), (4, 5, 10), (5, 6, 2), (6, 7, 1),
        (6, 8, 6), (7, 8, 7), (9, 10, 3), (10, 11, 5), (9, 11, 4),
    ];
    let edges: Vec<Edge> = raw
        .iter()
        .map(|&(u, v, weight)| Edge { u, v, weight })
        .collect();

    let (forest, components) = kruskal(12, &edges);
    for e in &forest {
        println!("{:>2} - {:<2} (w={})", e.u, e.v, e.weight);
    }
    let total: i32 = forest.iter().map(|e| e.weight).sum();
    println!("edges used: {}", forest.len());
    println!("total weight: {total}");
    println!("components: {components}");
    if let Some(heaviest) = forest.iter().max_by_key(|e| e.weight) {
        println!("bottleneck edge: {}-{}", heaviest.u, heaviest.v);
    }
}
