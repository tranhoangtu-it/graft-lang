fn main() {
    let x = 5;
    let x = x * 2;
    { let x = "inner"; println!("{x}"); }
    println!("{x}");
    let v: Vec<i32> = (1..=20).collect();
    let found = 'outer: loop {
        for a in &v { for b in &v { if a * a + b * b == 13 * 13 && a < b { break 'outer Some((*a, *b)); } } }
        break None;
    };
    println!("{:?}", found);
    let mut count = 0;
    'rows: for r in 0..5 { for c in 0..5 { if c == 3 { continue 'rows; } if r == 3 { break 'rows; } count += 1; } }
    println!("{count}");
    let label = 'found: { if count > 100 { break 'found "big"; } if count > 5 { break 'found "medium"; } "small" };
    println!("{label}");
    let s = String::from("abc");
    let s = s + "def";
    let s = s.chars().rev().collect::<String>();
    println!("{s}");
    let n = { let a = 3; let b = 4; a * a + b * b };
    println!("{n}");
    let t = (1, ("two", 3.0), [4, 5]);
    let (a, (b, c), [d, e]) = t;
    println!("{a} {b} {c} {d} {e} {}", t.1 .0);
    let mut stack = vec![1];
    while let Some(top) = stack.pop() { if top < 4 { stack.push(top + 1); stack.push(top + 2); } else { print!("{top} "); } }
    println!();
    let mut opt = Some(3);
    while let Some(i) = opt { opt = if i > 0 { Some(i - 1) } else { None }; }
    println!("{:?}", opt);
    let z = if let Some(k) = Some(4).filter(|k| k % 2 == 1) { k } else if n > 20 { -1 } else { 0 };
    println!("{z}");
    let arr = [[0u8; 3]; 2];
    println!("{:?} {}", arr, arr.len() * arr[0].len());
    let (q, r) = (17 / 5, 17 % 5);
    println!("{q} {r}");
    let mut a = [5, 4, 3, 2, 1];
    a[1..4].sort();
    println!("{:?}", a);
    a[..2].reverse();
    a.swap(0, 4);
    println!("{:?} {:?}", a, &a[1..=2]);
    for (i, c) in "héy".char_indices() { print!("{i}{c} "); }
    println!();
    let big = 1_000_000_007i64;
    let mut p = 1i64;
    for i in 1..=20 { p = p * i % big; }
    println!("{p}");
    let u = 3usize;
    println!("{}", u.saturating_sub(5) + u.pow(2) + usize::from(true));
    println!("{}", i32::try_from(300i64).is_ok() && u8::try_from(300i32).is_err());
}

