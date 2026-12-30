struct Text { list: Vec<String> } struct List<T> { items: Vec<T> } enum Set { On, Off } struct Map; struct String2;
impl Text { fn text(&self) -> String { self.list.join(" ") } fn list(&self) -> &Vec<String> { &self.list } fn len(&self) -> usize { self.text().len() } }
impl<T: Clone> List<T> { fn new() -> Self { List { items: Vec::new() } } fn add(&mut self, t: T) -> &mut Self { self.items.push(t); self } fn map<U, F: Fn(&T) -> U>(&self, f: F) -> List<U> { List { items: self.items.iter().map(|x| f(x)).collect() } } fn take(&self, n: usize) -> Vec<T> { self.items[..n].to_vec() } }
impl Set { fn set(&self) -> bool { matches!(self, Set::On) } }
impl Map { fn map(&self, uses: i32) -> i32 { let with = uses + 1; let string = with * 2; let list = [string, uses]; let map = list[0] + list[1]; map } }
fn text(s: &str) -> Text { Text { list: s.split(' ').map(|x| x.to_string()).collect() } }
fn list(n: i32) -> Vec<i32> { (0..n).collect() } fn map(x: i32) -> i32 { x + 1 } fn set(x: &mut i32, to: i32) { *x = to; } fn empty() -> bool { true }
fn min(a: i32, b: i32) -> i32 { println!("min"); if a < b { a } else { b } } fn max(v: &[i32]) -> i32 { *v.iter().max().unwrap() } fn abs(x: i32) -> i32 { println!("abs"); if x < 0 { -x } else { x } }
fn take(v: &mut Vec<i32>) -> Option<i32> { v.pop() } fn replace(s: &str) -> String { s.replace("a", "b") } fn swap(p: (i32, i32)) -> (i32, i32) { (p.1, p.0) } fn input() -> &'static str { "in" } fn range(a: i32, b: i32) -> Vec<i32> { (a..=b).collect() } fn copy(a: &[i32]) -> Vec<i32> { a.to_vec() } fn drop_all(v: &mut Vec<i32>) { v.clear(); } fn string(c: char, n: usize) -> String { c.to_string().repeat(n) }
fn main() {
    let t = text("a b"); println!("{} {} {}", t.text(), t.list().len(), t.len());
    let mut l = List::new(); l.add(1).add(2).add(3); println!("{:?} {:?}", l.map(|x| x * 2).items, l.take(2));
    println!("{} {} {}", Set::On.set(), Set::Off.set(), Map.map(2));
    let mut x = 1; set(&mut x, 5); println!("{:?} {} {} {}", list(3), map(1), x, empty());
    println!("{} {} {}", min(3, 2), max(&[1, 9, 2]), abs(-4)); println!("{} {}", std::cmp::min(1, 2), (-3i32).abs());
    let mut v = vec![1, 2]; println!("{:?} {} {:?} {} {:?} {:?}", take(&mut v), replace("banana"), swap((1, 2)), input(), range(1, 3), copy(&v)); drop_all(&mut v); println!("{:?} {}", v, string('x', 3));
    let _ = String2; let (none, some, unit, vec, option) = (1, 2, 3, 4, 5); println!("{}", none + some + unit + vec + option);
}