#[derive(Debug, Clone, PartialEq)]
struct Seat { row: u32, free: bool, name: String, price: u32 }
fn main() {
    let mut v: Vec<Seat> = (0..6).map(|i| Seat { row: i, free: i % 2 == 0, name: format!("s{}", i), price: 10 * (i * 7 % 5) }).collect();
    for s in v.iter_mut().filter(|s| s.free) { s.price += 1; }
    for (i, s) in v.iter_mut().skip(1).step_by(2).enumerate() { s.name.push_str(&i.to_string()); }
    for s in v.iter_mut().rev().take(2) { s.row *= 10; }
    if let Some(s) = v.iter_mut().filter(|s| s.free).min_by_key(|s| s.price) { s.free = false; s.name = "cheap".into(); }
    if let Some(s) = v.iter_mut().max_by_key(|s| s.price) { s.price = 0; }
    if let Some(s) = v.iter_mut().filter(|s| s.price > 10).next() { s.name = "first".to_string(); }
    if let Some(s) = v.iter_mut().rev().find(|s| s.free) { s.name = "last free".to_string(); }
    match v.iter_mut().skip(2).nth(1) { Some(Seat { row, .. }) => *row = 99, None => println!("none") }
    v.iter_mut().find(|s| s.row == 1).unwrap().price = 77;
    println!("{}", v.iter_mut().filter(|s| s.free).count());
    for s in &v { println!("{:?}", s); }
    let mut n = vec![5, 3, 8];
    *n.iter_mut().min().unwrap() = 30;
    if let Some(x) = n.iter_mut().max() { *x = -1; }
    println!("{:?}", n);
    let mut grid = vec![vec![0; 3]; 2];
    for (r, row) in grid.iter_mut().enumerate() { for (c, x) in row.iter_mut().enumerate().filter(|(c, _)| c % 2 == 0) { *x = r * 10 + c; } }
    println!("{:?}", grid);
    for (a, b) in n.iter_mut().zip([1, 2, 3]) { *a += b; }
    println!("{:?}", n);
    n.iter_mut().for_each(|x| *x *= 2);
    n.iter_mut().skip(1).for_each(|x| *x += 1);
    println!("{:?}", n);
}
