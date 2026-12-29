use std::collections::{BTreeMap, HashMap};
#[derive(Debug, Default, Clone, PartialEq)]
struct Acc {
    count: u32,
    total: f64,
    names: Vec<String>,
    by: BTreeMap<String, i32>,
    last: Option<String>,
    on: bool,
}
#[derive(Debug, Default)]
struct Pair(i32, String);
#[derive(Debug, Default, Clone, Copy, PartialEq)]
enum Mode {
    #[default]
    Idle,
    Busy,
}
#[derive(Debug, Default)]
struct Cfg {
    mode: Mode,
    acc: Acc,
    depth: usize,
}
fn main() {
    let a = Acc::default();
    let b: Acc = Default::default();
    let c = Acc {
        count: 3,
        ..Default::default()
    };
    let d = Acc {
        on: true,
        ..Acc::default()
    };
    println!("{:?}", a == b);
    println!("{:?} {:?}", c.count, d.on);
    let mut m: BTreeMap<String, Acc> = BTreeMap::new();
    m.entry("x".to_string()).or_insert_with(Acc::default).count += 1;
    m.entry("x".to_string()).or_default().total += 1.5;
    m.entry("y".to_string())
        .or_insert_with(Default::default)
        .names
        .push("n".into());
    println!("{:?}", m);
    let o: Option<Acc> = None;
    println!("{:?}", o.unwrap_or_default().count);
    let p = Pair::default();
    let cfg = Cfg::default();
    println!("{:?} {:?} {:?}", p, cfg, Mode::default());
    let n: i32 = Default::default();
    let s = String::default();
    let v: Vec<u8> = Vec::default();
    let h: HashMap<String, i32> = HashMap::default();
    println!("{n} {:?} {:?} {} {}", s, v, h.len(), u64::default());
    let t: (i32, String, bool) = Default::default();
    println!("{:?} {:?}", t, std::mem::take(&mut m).len());
}
