// How many elements a new array has, where a name says it: a constant or another type.
use std::collections::{BTreeMap, HashMap};

const N: usize = 3;
const LETTERS: usize = 2 * 13;
type Counts = [usize; 4];
type Row = [u8; N];
type Table = BTreeMap<String, Counts>;

#[derive(Debug, Default, Clone)]
struct State {
    counts: Counts,
    row: Row,
    named: [i32; N],
    table: Table,
}

fn zero() -> Counts {
    Default::default()
}

fn main() {
    let c: Counts = Default::default();
    println!("{:?} {:?}", c, zero());
    let mut s = State::default();
    println!("{:?}", s);
    s.table.entry("a".to_string()).or_default()[1] += 2;
    s.counts[3] = 1;
    println!("{:?} {:?}", s.table, s.counts);
    let mut m: HashMap<char, [u32; LETTERS]> = HashMap::new();
    m.entry('a').or_default()[LETTERS - 1] += 1;
    println!("{} {:?}", m[&'a'].len(), m[&'a'].iter().position(|x| *x == 1));
    let mut grids: BTreeMap<u8, [Row; 2]> = BTreeMap::new();
    grids.entry(1).or_default()[1][0] += 1;
    println!("{:?}", grids);
    let mut parts: BTreeMap<u8, ([u8; 2], u8)> = BTreeMap::new();
    parts.entry(1).or_default().0[1] += 1;
    parts.entry(1).or_default().1 += 4;
    println!("{:?}", parts);
    type Pair = [i64; 2];
    let mut pairs: HashMap<&str, Pair> = HashMap::new();
    for (word, i) in [("x", 0), ("y", 1), ("x", 1), ("x", 0)] {
        pairs.entry(word).or_default()[i] += 1;
    }
    println!("{:?} {:?}", pairs["x"], pairs["y"]);
    println!("{:?}", pairs.get("z").copied().unwrap_or_default());
}
