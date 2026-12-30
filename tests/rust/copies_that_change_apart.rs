#[derive(Debug, Clone, PartialEq)]
struct Board { cells: Vec<Vec<u8>>, name: String, size: (usize, usize) }
#[derive(Debug, Clone, Copy, PartialEq)]
struct Point { x: i32, y: i32 }
#[derive(Debug, Clone, Default)]
struct Config { name: String, retries: u32, tags: Vec<String>, origin: Option<Box<Config>> }
fn bump(mut p: Point) -> Point { p.x += 1; p }
fn grow(mut v: Vec<i32>) -> Vec<i32> { v.push(0); v }
fn main() {
    let a = Board { cells: vec![vec![0; 2]; 2], name: "a".into(), size: (2, 2) };
    let mut b = a.clone();
    b.cells[0][0] = 9;
    b.name.push('!');
    b.size.0 = 5;
    println!("{:?}\n{:?} {}", a, b, a == b);
    let mut c = b.clone();
    c.clone_from(&a);
    c.name.push('?');
    let mut text = String::from("x");
    text.clone_from(&a.name);
    let mut list = vec![vec![9]];
    list.clone_from(&a.cells);
    list[0][0] = 4;
    println!("{:?} {} {:?} {:?}", c, text, list, a.cells);
    let p = Point { x: 1, y: 2 };
    let mut q = p;
    q.x = 7;
    let r = bump(p);
    println!("{:?} {:?} {:?}", p, q, r);
    let arr = [p, q];
    let mut arr2 = arr;
    arr2[0].y = -1;
    println!("{:?} {:?}", arr, arr2);
    let mut grid = vec![vec![1, 2]; 3];
    grid[1][0] = 5;
    let row = grid[1].clone();
    grid[1][1] = 6;
    println!("{:?} {:?}", grid, row);
    let mut rows = vec![Vec::new(); 2];
    rows[0].push(1);
    println!("{:?}", rows);
    let base = vec![1, 2];
    let longer = grow(base.clone());
    println!("{:?} {:?}", base, longer);
    let words = vec!["a".to_string(), "b".to_string()];
    let mut copy: Vec<String> = words.iter().cloned().collect();
    copy[0].push('x');
    let upper: Vec<String> = words.iter().map(|w| w.to_uppercase()).collect();
    println!("{:?} {:?} {:?}", words, copy, upper);
    let refs: Vec<&String> = words.iter().collect();
    let owned: Vec<String> = refs.iter().map(|s| (*s).clone()).collect();
    println!("{:?} {}", owned, refs.len());
    let conf = Config { name: "x".into(), retries: 2, ..Default::default() };
    let mut next = Config { retries: 3, origin: Some(Box::new(conf.clone())), ..conf.clone() };
    next.tags.push("t".into());
    if let Some(o) = next.origin.as_mut() { o.name.push('y'); }
    println!("{:?}\n{:?}", conf, next);
    let opt = Some(vec![1]);
    let mut opt2 = opt.clone();
    if let Some(v) = opt2.as_mut() { v.push(2); }
    println!("{:?} {:?}", opt, opt2);
    let tuple = (vec![1], String::from("s"));
    let mut t2 = tuple.clone();
    t2.0.push(2);
    t2.1.push('!');
    println!("{:?} {:?}", tuple, t2);
    let s = String::from("abc");
    let mut t = s.clone();
    t.push('d');
    let u = s.to_owned() + "e";
    println!("{} {} {}", s, t, u);
    let slice = &base[..];
    let mut v2 = slice.to_vec();
    v2[0] = 100;
    let mut v3 = slice.to_owned();
    v3.reverse();
    println!("{:?} {:?} {:?}", base, v2, v3);
    let mut x = vec![1, 2];
    let mut y = vec![3];
    std::mem::swap(&mut x, &mut y);
    let old = std::mem::replace(&mut x, vec![7, 7]);
    let taken = std::mem::take(&mut y);
    println!("{:?} {:?} {:?} {:?}", x, y, old, taken);
}
