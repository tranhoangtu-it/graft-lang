use std::collections::{BTreeMap, BinaryHeap, HashMap};
use std::cmp::Reverse;
use std::io::Write;

#[derive(Clone, Debug, PartialEq)]
struct Level { start: i32, size: i32 }
impl Default for Level { fn default() -> Self { Level { start: 5, size: 6 } } }
#[derive(Default, Debug)]
struct Holder { level: Level, count: i32, names: Vec<String>, maybe: Option<Level> }
#[derive(Default, Debug, Clone)]
struct Board { cells: [[i32; 3]; 2], books: [BTreeMap<u64, i32>; 2], total: u64 }
#[derive(Default, Debug, Clone, Copy, PartialEq)]
enum Mood { Bad, #[default] Fine, Good }
type Pair = [Vec<i32>; 2];
struct Grid { rows: [i64; 4] }
impl Grid {
    fn new() -> Self { Grid { rows: [0; 4] } }
    fn copy(&self) -> [i64; 4] { let mut r = self.rows; r[0] += 100; r }
}
#[derive(Debug, Clone, PartialEq)]
enum Shape { Circle(i32), Rect(i32, i32), Empty }
fn sides(s: &Shape) -> i32 { match s { Shape::Rect(..) => 4, Shape::Circle(..) => 1, Shape::Empty => 0 } }
fn put(pair: &mut Pair, side: usize, x: i32) { pair[side].push(x); }
fn report(out: &mut impl Write, n: i32) -> std::io::Result<()> { writeln!(out, "n is {}", n)?; Ok(()) }
fn show<W: Write>(out: &mut W, s: &str) { out.write_all(s.as_bytes()).unwrap(); }

fn main() {
    let x: Level = Default::default();
    println!("{:?} {:?}", x, Level::default());
    println!("{:?}", Level { size: 9, ..Default::default() });
    let mut h: HashMap<i32, Level> = HashMap::new();
    h.entry(1).or_default().size += 1;
    h.entry(1).or_default().size += 1;
    println!("{:?}", h[&1]);
    let mut b: BTreeMap<String, Level> = BTreeMap::new();
    b.entry("a".to_string()).or_default().start *= 2;
    println!("{:?}", b);
    let o: Option<Level> = None;
    println!("{:?}", o.unwrap_or_default());
    let mut y = Level { start: 1, size: 2 };
    let old = std::mem::take(&mut y);
    println!("{:?} {:?}", old, y);
    println!("{:?}", Holder::default());
    let mut hs: HashMap<&str, Holder> = HashMap::new();
    hs.entry("k").or_default().names.push("n".to_string());
    println!("{:?}", hs["k"]);
    let mut board = Board::default();
    board.cells[1][2] = 7; board.books[1].insert(3, 4);
    let second = board.clone(); board.cells[0][0] = 1;
    println!("{:?} {:?}", board, second.cells);
    println!("{:?} {}", Mood::default(), Mood::default() == Mood::Fine);
    let mut moods: HashMap<i32, Mood> = HashMap::new();
    println!("{:?} {:?} {:?}", moods.entry(2).or_default(), Mood::Bad, Mood::Good);
    let mut p: Pair = [Vec::new(), vec![1]];
    put(&mut p, 0, 4); put(&mut p, 1, 5);
    println!("{:?} {}", p, p.len());
    let g = Grid::new(); let c = g.copy();
    println!("{:?} {:?}", g.rows, c);
    println!("{} {} {}", sides(&Shape::Rect(1, 2)), sides(&Shape::Circle(1)), sides(&Shape::Empty));
    let free: BinaryHeap<Reverse<usize>> = (1..=3).map(Reverse).collect();
    println!("{:?}", free.into_sorted_vec().into_iter().map(|r| r.0).collect::<Vec<_>>());
    let near: Vec<i32> = [(1 > 0).then(|| x.start - 1), (0 > 1).then(|| 7), true.then_some(9)].into_iter().flatten().collect();
    println!("{:?} {:?}", near, "12 x 3".split(' ').map(|w| w.parse::<i32>().ok()).collect::<Vec<_>>());
    println!("{:?}", vec![1, 2].into_iter().map(Some).collect::<Vec<_>>());
    let mut s = String::from("a");
    s.extend(std::iter::repeat('-').take(3)); s.extend(["x", "y"]);
    println!("{s}");
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    report(&mut out, 3).unwrap(); show(&mut out, "text\n"); out.flush().unwrap();
    std::io::stdout().write_all("end\n".as_bytes()).unwrap();
}
