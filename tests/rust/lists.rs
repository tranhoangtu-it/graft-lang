// Lists and iterators.
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, PartialEq)]
struct Item {
    name: String,
    price: f64,
    count: u32,
}

fn total(items: &[Item]) -> f64 {
    items.iter().map(|i| i.price * i.count as f64).sum()
}

fn bfs(graph: &Vec<Vec<usize>>, start: usize) -> Vec<i32> {
    let mut dist = vec![-1; graph.len()];
    let mut queue = VecDeque::new();
    dist[start] = 0;
    queue.push_back(start);
    while let Some(u) = queue.pop_front() {
        for &v in &graph[u] {
            if dist[v] == -1 {
                dist[v] = dist[u] + 1;
                queue.push_back(v);
            }
        }
    }
    dist
}

fn compare(a: &(i32, i32), b: &(i32, i32)) -> Ordering {
    match a.0.cmp(&b.0) {
        Ordering::Less => Ordering::Greater,
        Ordering::Greater => Ordering::Less,
        Ordering::Equal => a.1.cmp(&b.1),
    }
}

fn main() {
    let v = vec![5, 3, 8, 1, 9, 2];
    let max = v.iter().max().unwrap();
    let min = v.iter().copied().min().unwrap_or(0);
    println!("{max} {min} {}", v.iter().sum::<i32>());
    println!("{:?}", v.iter().map(|x| x * x).filter(|x| x % 2 == 1).collect::<Vec<i32>>());
    println!("{:?} {:?}", v.iter().position(|&x| x == 8), v.iter().position(|&x| x == 7));
    println!("{} {}", v.iter().any(|&x| x > 8), v.iter().all(|x| *x > 1));
    println!("{:?}", v.iter().take(2).chain(v.iter().skip(4)).collect::<Vec<_>>());
    println!("{:?}", v.windows(2).map(|w| w[1] - w[0]).collect::<Vec<i32>>());
    println!("{:?}", v.chunks(4).map(|c| c.len()).collect::<Vec<_>>());
    println!("{}", v.iter().fold(0, |acc, x| acc * 2 + x));
    println!("{:?}", v.iter().zip(1..=6).map(|(a, b)| a * b).max().unwrap());

    let mut sorted = v.clone();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    println!("{sorted:?} {}", sorted.contains(&8));
    sorted.sort();
    println!("{:?} {:?} {:?}", sorted, sorted.binary_search(&5), sorted.binary_search(&4));
    sorted.dedup();
    sorted.retain(|x| x % 3 != 0);
    sorted.insert(1, 100);
    sorted.swap(0, 2);
    println!("{:?} {:?} {:?}", sorted, sorted.first(), sorted.last());
    let mut floats = vec![2.5, -1.0, 7.25];
    floats.sort_by(|a, b| b.partial_cmp(a).unwrap());
    println!("{:?} {:.3}", floats, floats.iter().sum::<f64>() / floats.len() as f64);

    let items = vec![
        Item { name: "pen".to_string(), price: 1.5, count: 4 },
        Item { name: "book".to_string(), price: 12.25, count: 2 },
    ];
    println!("{:.2}", total(&items));
    let dear = items.iter().max_by(|a, b| a.price.partial_cmp(&b.price).unwrap()).unwrap();
    println!("{} {}", dear.name, items[0] == items[0].clone());
    let by_name: HashMap<String, u32> = items.iter().map(|i| (i.name.clone(), i.count)).collect();
    println!("{:?} {}", by_name.get("book"), by_name.contains_key("ink"));

    let graph = vec![vec![1, 2], vec![3], vec![3], vec![], vec![0]];
    println!("{:?}", bfs(&graph, 0));

    let a: HashSet<i32> = [1, 2, 3].into_iter().collect();
    let b: HashSet<i32> = HashSet::from([2, 3, 4]);
    let mut both: Vec<_> = a.intersection(&b).cloned().collect();
    both.sort();
    println!("{:?} {}", both, a.union(&b).count());

    let mut pairs = vec![(1, 5), (2, 1), (1, 2), (3, 0)];
    pairs.sort_by(compare);
    println!("{:?}", pairs);
    let (small, large): (Vec<i32>, Vec<i32>) = v.iter().partition(|&&x| x < 5);
    println!("{:?} {:?}", small, large);

    let mut grid = vec![vec![0; 4]; 3];
    for (r, row) in grid.iter_mut().enumerate() {
        for (c, cell) in row.iter_mut().enumerate() {
            *cell = r * 4 + c;
        }
    }
    println!("{:?}", grid[2]);
    let columns: Vec<usize> = (0..4).map(|c| grid.iter().map(|row| row[c]).sum()).collect();
    println!("{:?}", columns);
    let flat: Vec<usize> = grid.into_iter().flatten().filter(|x| x % 5 == 0).collect();
    println!("{:?}", flat);
    println!("{:?}", (1..=4).flat_map(|i| (0..i).map(move |j| i * j)).collect::<Vec<_>>());
    println!("{:?}", (0..10).rev().step_by(3).collect::<Vec<_>>());
    let mut x = 10;
    let mut y = 20;
    std::mem::swap(&mut x, &mut y);
    println!("{x} {y} {} {}", x.max(y), std::cmp::min(x, y));
}
