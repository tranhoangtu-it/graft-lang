struct DisjointSet {
    parent: Vec<usize>,
    size: Vec<usize>,
    groups: usize,
}

impl DisjointSet {
    fn new(n: usize) -> Self {
        DisjointSet {
            parent: (0..n).collect(),
            size: vec![1; n],
            groups: n,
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
        let (mut a, mut b) = (self.find(a), self.find(b));
        if a == b {
            return false;
        }
        if self.size[a] < self.size[b] {
            std::mem::swap(&mut a, &mut b);
        }
        self.parent[b] = a;
        self.size[a] += self.size[b];
        self.groups -= 1;
        true
    }
}

fn main() {
    let cities = ["Ash", "Birch", "Cedar", "Dune", "Elm", "Fern", "Glen", "Holt"];
    let mut roads = vec![
        (0, 1, 7), (0, 3, 5), (1, 2, 8), (1, 3, 9), (1, 4, 7), (2, 4, 5),
        (3, 4, 15), (3, 5, 6), (4, 5, 8), (4, 6, 9), (5, 6, 11),
    ];
    roads.sort_by_key(|&(a, b, w)| (w, a, b));

    let mut set = DisjointSet::new(cities.len());
    let mut total = 0;
    let mut rejected = 0;
    for &(a, b, w) in &roads {
        if set.union(a, b) {
            total += w;
            println!("build {:>5} - {:<5} cost {w:>2}", cities[a], cities[b]);
        } else {
            rejected += 1;
        }
    }
    println!("total cost {total}, rejected {rejected}, components {}", set.groups);

    let mut clusters: Vec<Vec<&str>> = vec![Vec::new(); cities.len()];
    for (i, name) in cities.iter().enumerate() {
        clusters[set.find(i)].push(name);
    }
    for (i, members) in clusters.iter().filter(|c| !c.is_empty()).enumerate() {
        println!("cluster {}: {}", i + 1, members.join(" "));
    }
}
