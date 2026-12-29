struct Fenwick {
    tree: Vec<i64>,
}

impl Fenwick {
    fn new(n: usize) -> Self {
        Self { tree: vec![0; n + 1] }
    }

    fn add(&mut self, index: usize, delta: i64) {
        let mut i = index + 1;
        while i < self.tree.len() {
            self.tree[i] += delta;
            i += i & i.wrapping_neg();
        }
    }

    fn prefix(&self, count: usize) -> i64 {
        let mut i = count;
        let mut acc = 0;
        while i > 0 {
            acc += self.tree[i];
            i &= i - 1;
        }
        acc
    }
}

fn inversions(values: &[usize]) -> i64 {
    let max = values.iter().copied().max().map_or(0, |m| m + 1);
    let mut seen = Fenwick::new(max);
    values
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let not_larger = seen.prefix(v + 1);
            seen.add(v, 1);
            i as i64 - not_larger
        })
        .sum()
}

struct Lcg(u64);

impl Lcg {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (self.0 >> 33) % bound
    }
}

fn main() {
    let mut rng = Lcg(2024);
    let mut values: Vec<usize> = (0..16).collect();
    for i in (1..values.len()).rev() {
        let j = rng.below(i as u64 + 1) as usize;
        values.swap(i, j);
    }
    println!("permutation: {values:?}");
    println!("inversions: {}", inversions(&values));

    let brute = (0..values.len())
        .flat_map(|i| (i + 1..values.len()).map(move |j| (i, j)))
        .filter(|&(i, j)| values[i] > values[j])
        .count();
    println!("brute force: {brute}");

    let mut bars = Fenwick::new(values.len());
    for (i, &v) in values.iter().enumerate() {
        bars.add(i, v as i64);
    }
    for width in [4, 8, 16] {
        let sums: Vec<i64> = (0..values.len())
            .step_by(width)
            .map(|s| bars.prefix(s + width) - bars.prefix(s))
            .collect();
        println!("block {width:>2}: {sums:?}");
    }
}
