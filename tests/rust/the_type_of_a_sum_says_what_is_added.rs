// `sum::<u16>()` says of what kind the numbers of the list are, if nothing else does. What is
// written there is for the sum alone, not for an index of the program before it.
use std::collections::HashMap;
use std::ops::{Add, Index};

struct Grid {
    width: usize,
    cells: Vec<Vec<u8>>,
}

impl Index<(usize, usize)> for Grid {
    type Output = Vec<u8>;
    fn index(&self, at: (usize, usize)) -> &Vec<u8> {
        &self.cells[at.1 * self.width + at.0]
    }
}

#[derive(Clone, Copy)]
struct Steps(u8);

impl Add for Steps {
    type Output = Steps;
    fn add(self, other: Steps) -> Steps {
        Steps(self.0 + other.0)
    }
}

impl Steps {
    fn list(self) -> Vec<u16> {
        (0..self.0).map(u16::from).collect()
    }
}

struct Item {
    count: u32,
    price: f32,
}

fn main() {
    let v = vec![1, 2, 3];
    println!("{}", v.iter().sum::<u64>());
    println!("{}", !v[0]);
    let w = [3, 4];
    println!("{} {}", w.iter().map(|x| x * 2).sum::<u16>(), !w[1]);

    // As numbers of 32 bits, not as ones of 64 that are rounded at the end.
    println!("{}", [0.1, 0.2, 0.7].iter().sum::<f32>());
    println!("{}", (0..5).map(|i| i as f32 * 0.1).sum::<f32>());

    println!("{}", !(1..=4).sum::<u8>());
    println!("{}", (1..5).product::<u32>().wrapping_sub(25));

    let mut counts = HashMap::new();
    for word in ["a", "b", "a"] {
        *counts.entry(word).or_insert(0) += 1;
    }
    println!("{} {}", counts.values().sum::<u32>(), !counts["a"]);

    let items = [Item { count: 1, price: 0.1 }, Item { count: 2, price: 0.7 }];
    println!("{}", items.iter().map(|i| i.count as f32 * i.price).sum::<f32>());
    println!("{}", items.iter().map(|_| 1).sum::<usize>());
    println!("{}", "1234".chars().filter_map(|c| c.to_digit(10)).sum::<u32>());

    let grid = Grid { width: 2, cells: vec![vec![1, 2], vec![3, 4]] };
    println!("{}", grid[(1, 0)].iter().map(|&x| x as u32).sum::<u32>());
    println!("{}", grid[(0, 0)].iter().sum::<u8>());
    println!("{:?}", grid[(1, 0)].iter().map(|x| x * 2).collect::<Vec<u8>>());
    println!("{}", (Steps(2) + Steps(3)).list().iter().sum::<u16>());
}
