// Compare with rustc: closures change what is around them.
#![allow(unused)]
#[derive(Debug, Clone, Copy)] struct P { x: i32, y: i32 }
fn main() {
    let mut log = Vec::new(); let mut n = 0;
    let ps = [P { x: 1, y: 2 }, P { x: 3, y: 4 }];
    ps.iter().for_each(|&P { x, y }| { n += x; log.push((x, y)); });
    println!("{n} {log:?}");
    let mut add = |P { x, .. }: P, (a, .., b): (i32, i32, i32)| { n += x * a - b; n };
    println!("{} {}", add(ps[0], (2, 0, 1)), add(ps[1], (2, 0, 1)));
    println!("{n}");
    let fs: Vec<Box<dyn Fn((i32, i32)) -> i32>> = vec![Box::new(|(a, b)| a + b), Box::new(move |(a, _)| a * n), Box::new(|(.., b)| b)];
    println!("{:?}", fs.iter().map(|f| f((3, 4))).collect::<Vec<_>>());
    let best = ps.iter().copied().reduce(|a @ P { x: ax, .. }, b @ P { x: bx, .. }| if ax > bx { a } else { b });
    println!("{best:?}");
    let mut sorted = vec![(2, 'b', 0.5), (1, 'z', 0.1), (2, 'a', 0.9)];
    sorted.sort_by(|(a, c, ..), (b, d, ..)| a.cmp(b).then(d.cmp(c)));
    println!("{sorted:?}");
    sorted.retain(|&(n, ..)| n > 1);
    println!("{sorted:?} {:?}", sorted.iter().map(|(.., f)| f).cloned().fold(f64::MIN, f64::max));
    sorted.dedup_by_key(|(n, ..)| *n);
    println!("{sorted:?}");
}
