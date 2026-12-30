// The parameters of a closure can be patterns: a struct, a `Reverse`, either in a tuple.
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

#[derive(Debug, Clone, Copy)]
struct Point {
    x: i32,
    y: i32,
}

#[derive(Debug)]
struct Person {
    name: String,
    age: u32,
}

#[derive(Debug, Clone)]
struct Task {
    id: u32,
    rank: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Id(u32);

struct Meters(f64);

fn main() {
    let mut heap = BinaryHeap::new();
    for x in [5, 1, 4] {
        heap.push(Reverse(x));
    }
    println!("{:?} {:?}", heap.pop().map(|Reverse(x)| x), heap.peek().map(|Reverse(x)| *x));
    let mut far: BinaryHeap<(Reverse<u32>, usize)> = BinaryHeap::new();
    far.push((Reverse(5), 1));
    far.push((Reverse(2), 7));
    println!("{:?}", far.pop().map(|(Reverse(d), u)| (d, u)));

    let points = vec![Point { x: 1, y: 2 }, Point { x: 3, y: 4 }];
    let xs: Vec<i32> = points.iter().map(|Point { x, .. }| *x).collect();
    let area: i32 = points.iter().map(|&Point { x, y }| x * y).sum();
    let high = points.iter().filter(|Point { y, .. }| *y > 2).count();
    println!("{:?} {} {}", xs, area, high);
    let ys: Vec<i32> = points.into_iter().map(|Point { y: up, .. }| up).collect();
    println!("{:?}", ys);

    let people = vec![
        Person { name: "Ann".into(), age: 3 },
        Person { name: "Bo".into(), age: 5 },
    ];
    let said: Vec<String> = people
        .iter()
        .map(|Person { name, age }| format!("{} is {}", name, age))
        .collect();
    println!("{:?}", said);
    let names: Vec<String> = people.into_iter().map(|Person { name, .. }| name).collect();
    println!("{:?}", names);

    let mut tasks = vec![Task { id: 1, rank: 5 }, Task { id: 2, rank: 3 }, Task { id: 3, rank: 4 }];
    tasks.sort_by(|Task { rank: a, .. }, Task { rank: b, .. }| a.cmp(b));
    tasks.iter_mut().for_each(|Task { rank, .. }| *rank += 10);
    println!("{:?}", tasks);
    tasks.retain(|Task { id, .. }| *id != 1);
    println!("{:?} {:?}", tasks, tasks.iter().position(|&Task { id, .. }| id == 3));

    let mut by_id = HashMap::new();
    by_id.insert(Id(1), "a");
    by_id.insert(Id(2), "b");
    let mut ids: Vec<(u32, &str)> = by_id.iter().map(|(Id(n), s)| (*n, *s)).collect();
    ids.sort();
    println!("{:?}", ids);

    let lengths = [Meters(1.5), Meters(2.0)];
    println!("{}", lengths.iter().map(|Meters(m)| m).sum::<f64>());
    let scaled = |Meters(m): &Meters, by: f64| m * by;
    println!("{}", scaled(&lengths[0], 2.0));
    let more = |Meters(m): Meters| {
        let sum = m + 1.0;
        sum
    };
    println!("{}", more(Meters(4.0)));
}
