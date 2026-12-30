// Compare with rustc: loops with patterns and labels.
#![allow(unused)]
fn main() {
    let grid = [(1, [1, 2, 3]), (2, [4, 5, 6]), (3, [7, 8, 9])];
    'rows: for (r, [a, .., c]) in grid { for (i, x) in [a, c].iter().enumerate() { if x % 4 == 0 { continue 'rows; } if *x == 9 { break 'rows; } println!("{r} {i} {x}"); } }
    let mut out = vec![];
    for (i, &(a, [b, ..])) in grid.iter().enumerate() { if i == 1 { continue; } out.push(a * b); }
    println!("{out:?}");
    let found = 'f: { for (n, [_, m, _]) in &grid { if m % 5 == 0 { break 'f Some((n, m)); } } None };
    println!("{found:?}");
    let mut pairs = vec![(1, String::from("a")), (2, String::from("b"))];
    for (n, s) in pairs.iter_mut() { *n += 1; s.push_str(&n.to_string()); }
    for (n, mut s) in pairs.iter().map(|(n, s)| (*n, s.clone())) { s.push('?'); println!("{n}{s}"); }
    while let Some((n, s)) = pairs.pop() { if n == 2 { break; } println!("{n}{s}"); }
    for ((a, b), c) in [(1, 2), (3, 4)].iter().zip("xy".chars()) { println!("{a}{b}{c}"); }
    for (i, (a, b)) in [("p", 1), ("q", 2)].into_iter().enumerate().skip(1) { println!("{i}{a}{b}"); }
}
