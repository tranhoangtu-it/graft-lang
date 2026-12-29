// Graphs, heaps, and tables on the screen.
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

type Graph = HashMap<usize, Vec<(usize, u64)>>;

fn dijkstra(adj: &Vec<Vec<(usize, u64)>>, start: usize) -> Vec<Option<u64>> {
    let mut dist: Vec<Option<u64>> = vec![None; adj.len()];
    let mut heap = BinaryHeap::new();
    heap.push(Reverse((0u64, start)));
    while let Some(Reverse((d, u))) = heap.pop() {
        if let Some(best) = dist[u] {
            if best <= d {
                continue;
            }
        }
        dist[u] = Some(d);
        for &(v, w) in &adj[u] {
            if dist[v].is_none() {
                heap.push(Reverse((d + w, v)));
            }
        }
    }
    dist
}

fn topological(n: usize, edges: &[(usize, usize)]) -> Option<Vec<usize>> {
    let mut degree = vec![0; n];
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(a, b) in edges {
        next[a].push(b);
        degree[b] += 1;
    }
    let mut queue: VecDeque<usize> = (0..n).filter(|&i| degree[i] == 0).collect();
    let mut order = Vec::with_capacity(n);
    while let Some(u) = queue.pop_front() {
        order.push(u);
        for &v in next[u].iter() {
            degree[v] -= 1;
            if degree[v] == 0 {
                queue.push_back(v);
            }
        }
    }
    if order.len() == n { Some(order) } else { None }
}

fn find(parent: &mut Vec<usize>, x: usize) -> usize {
    if parent[x] != x {
        let root = find(parent, parent[x]);
        parent[x] = root;
    }
    parent[x]
}

fn islands(grid: &[&str]) -> usize {
    let cells: Vec<Vec<char>> = grid.iter().map(|r| r.chars().collect()).collect();
    let (h, w) = (cells.len() as i32, cells[0].len() as i32);
    let mut seen = HashSet::new();
    let mut count = 0;
    for r in 0..h {
        for c in 0..w {
            if cells[r as usize][c as usize] != '#' || !seen.insert((r, c)) {
                continue;
            }
            count += 1;
            let mut stack = vec![(r, c)];
            while let Some((y, x)) = stack.pop() {
                for (dy, dx) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
                    let (ny, nx) = (y + dy, x + dx);
                    if ny < 0 || nx < 0 || ny >= h || nx >= w {
                        continue;
                    }
                    if cells[ny as usize][nx as usize] == '#' && seen.insert((ny, nx)) {
                        stack.push((ny, nx));
                    }
                }
            }
        }
    }
    count
}

fn main() {
    let adj = vec![vec![(1, 7), (2, 9), (5, 14)], vec![(2, 10), (3, 15)], vec![(3, 11), (5, 2)], vec![(4, 6)], vec![], vec![(4, 9)], vec![]];
    let dist = dijkstra(&adj, 0);
    for (i, d) in dist.iter().enumerate() {
        match d {
            Some(d) => println!("{i:>2} {d:>5}"),
            None => println!("{:>2} {:>5}", i, "-"),
        }
    }
    println!("{:?}", topological(5, &[(0, 1), (1, 2), (0, 3), (3, 2), (2, 4)]));
    println!("{:?}", topological(2, &[(0, 1), (1, 0)]));

    let mut parent: Vec<usize> = (0..6).collect();
    let mut total = 0;
    let mut edges = vec![(4, 0, 1), (1, 1, 2), (3, 0, 2), (7, 3, 4), (2, 2, 3), (9, 4, 5), (5, 3, 5)];
    edges.sort_by_key(|&(w, _, _)| w);
    for (w, a, b) in edges {
        let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
        if ra != rb {
            parent[ra] = rb;
            total += w;
        }
    }
    println!("{total}");
    println!("{}", islands(&["##..#", "#..##", "..#..", "##..#"]));

    let mut best = BinaryHeap::new();
    for x in [5, 1, 8, 3] {
        best.push(x);
    }
    println!("{:?} {:?} {}", best.pop(), best.peek(), best.len());
    println!("{:?}", best.into_sorted_vec());

    let mut graph: Graph = HashMap::new();
    graph.entry(1).or_default().push((2, 5));
    graph.entry(1).or_insert_with(Vec::new).push((3, 6));
    println!("{:?} {}", graph[&1], graph.contains_key(&2));

    let rows = vec![("name", 12.5), ("longer name", 3.25), ("x", 100.0)];
    let width = rows.iter().map(|(n, _)| n.len()).max().unwrap_or(0);
    let digits = 1;
    for (name, value) in &rows {
        println!("|{name:<width$}|{:>8.digits$}|", value);
    }
    println!("{}", "-".repeat(width + 11));
    let mut words = "the quick brown fox jumps over the lazy dog".split_whitespace();
    let first = words.next().unwrap();
    let second = words.next().unwrap();
    println!("{first} {second} {}", words.collect::<Vec<_>>().join("_"));
    let mut scores = vec![("ann", 3), ("bob", 9), ("cat", 9)];
    scores.sort_by_key(|s| (Reverse(s.1), s.0));
    println!("{:?}", scores);
    'outer: for i in 2..30 {
        for j in 2..i {
            if i % j == 0 {
                continue 'outer;
            }
        }
        print!("{i} ");
    }
    println!();
}
