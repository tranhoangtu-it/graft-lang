// Small programs with entries of maps, sets with operators, heaps, texts of types of their own and
// names that the library has as well.
use std::collections::btree_map::Entry;
use std::collections::hash_map::Entry;
use std::collections::hash_map::HashMap;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::collections::BinaryHeap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::fmt;
use std::fmt;
use std::fmt::Display;
use std::time::Duration;

struct Cache {
    m: HashMap<String, (u32, String)>,
    tick: u32,
}
impl Cache {
    fn get(&mut self, k: &str, make: impl Fn(&str) -> String) -> String {
        self.tick += 1;
        match self.m.entry(k.to_string()) {
            Entry::Occupied(mut e) => {
                e.get_mut().0 = self.tick;
                e.get().1.clone()
            }
            Entry::Vacant(e) => {
                let v = make(e.key());
                e.insert((self.tick, v)).1.clone()
            }
        }
    }
}
fn case_lru_entry() {
    let mut c = Cache {
        m: HashMap::new(),
        tick: 0,
    };
    println!(
        "{} {} {}",
        c.get("a", |k| k.repeat(2)),
        c.get("b", |k| k.to_uppercase()),
        c.get("a", |_| "never".into())
    );
    let mut v: Vec<_> = c.m.iter().collect();
    v.sort();
    println!("{:?}", v);
}

fn case_entry_string_values() {
    let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (k, v) in [("x", "1"), ("y", "2"), ("x", "3"), ("y", "")] {
        match m.entry(k.to_string()) {
            Entry::Occupied(mut o) => {
                if v.is_empty() {
                    let gone = o.remove();
                    println!("gone {:?}", gone);
                } else {
                    o.get_mut().push(v.to_string());
                }
            }
            Entry::Vacant(s) => {
                s.insert(vec![v.to_string()]);
            }
        }
    }
    println!("{:?}", m);
}

fn case_entry_drop_unused() {
    let mut m: HashMap<String, String> = HashMap::new();
    m.insert("k".into(), "v".into());
    let has = matches!(m.entry("k".to_string()), Entry::Occupied(_));
    let no = matches!(m.entry("z".to_string()), Entry::Vacant(_));
    println!("{} {} {}", has, no, m.len());
}

fn case_entry_loop_many() {
    let mut m: BTreeMap<u32, u32> = BTreeMap::new();
    for i in 0..2000u32 {
        match m.entry(i * 7 % 613) {
            Entry::Occupied(mut o) => {
                let v = o.get_mut();
                *v += 1;
                if *v > 2 {
                    o.remove_entry();
                }
            }
            Entry::Vacant(v) => {
                v.insert(1);
            }
        }
    }
    println!(
        "{} {:?} {:?} {}",
        m.len(),
        m.first_key_value(),
        m.last_key_value(),
        m.values().sum::<u32>()
    );
}

struct D(i32);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
fn case_entry_drop_values() {
    let mut m: HashMap<i32, D> = HashMap::new();
    m.insert(1, D(1));
    if let Entry::Occupied(mut o) = m.entry(1) {
        let old = o.insert(D(2));
        println!("old {}", old.0);
    }
    if let Entry::Occupied(o) = m.entry(1) {
        let d = o.remove();
        println!("took {}", d.0);
    }
    if let Entry::Vacant(v) = m.entry(3) {
        v.insert(D(3));
    }
    println!("end {}", m.len());
}

fn case_first_entry_queue() {
    let mut q: BTreeMap<u32, Vec<&str>> = BTreeMap::new();
    q.entry(5).or_default().push("late");
    q.entry(1).or_default().push("a");
    q.entry(1).or_default().push("b");
    while let Some(mut e) = q.first_entry() {
        let t = *e.key();
        let job = e.get_mut().remove(0);
        println!("{} {}", t, job);
        if e.get().is_empty() {
            e.remove();
        }
    }
}

fn case_retain_changes() {
    let mut m: HashMap<String, i32> = [("a", 1), ("b", 2), ("c", 3)]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    m.retain(|k, v| {
        *v -= 1;
        *v > 0 && k != "c"
    });
    println!("{:?}", m);
}

fn case_retain_plain() {
    let mut m: BTreeMap<i32, String> = (0..5).map(|i| (i, "x".repeat(i as usize))).collect();
    m.retain(|_, v| v.len() % 2 == 0);
    println!("{:?}", m);
    let lim = 3;
    m.retain(|&k, _| k < lim);
    println!("{:?}", m);
}

fn case_graph_sets() {
    let mut g: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (a, b) in [("x", "y"), ("x", "z"), ("y", "z")] {
        g.entry(a).or_default().insert(b);
        g.entry(b).or_default().insert(a);
    }
    let common = &g["x"] & &g["y"];
    println!("{:?} {:?}", common, &g["x"] - &g["z"]);
    let all = g.values().fold(BTreeSet::new(), |a, s| &a | s);
    println!("{:?}", all);
}

fn case_set_op_methods_chain() {
    let a: HashSet<i32> = (1..6).collect();
    let b: HashSet<i32> = (4..9).collect();
    let mut c: Vec<_> = (&a ^ &b).into_iter().collect();
    c.sort_unstable();
    println!("{:?} {}", c, (&a | &b).contains(&8));
    let n = (&a & &b).iter().map(|x| x * 2).sum::<i32>();
    println!("{}", n);
    if (&a - &b).is_empty() {
        println!("none");
    } else {
        println!("some");
    }
}

fn field(line: &str) -> Option<Result<(String, i32), std::num::ParseIntError>> {
    let (k, v) = line.split_once('=')?;
    Some(v.trim().parse::<i32>().map(|n| (k.trim().to_string(), n)))
}
fn case_parse_config() {
    for l in ["a = 1", "b", "c = x"] {
        println!("{:?}", field(l).transpose());
    }
    let all: Result<Vec<_>, _> = ["a=1", "b=2"].iter().filter_map(|l| field(l)).collect();
    println!("{:?}", all);
}

fn num(s: &str) -> Option<i32> {
    s.parse().ok()
}
fn case_flat_map_named() {
    let v: Vec<i32> = "1 b 3".split(' ').flat_map(num).collect();
    println!("{:?}", v);
    let w: Vec<i32> = "1 b 3".split(' ').flat_map(|s| num(s)).collect();
    println!("{:?}", w);
}

fn case_flat_map_get() {
    let m = HashMap::from([("a", 1), ("b", 2)]);
    let v: Vec<i32> = ["a", "z", "b"]
        .iter()
        .flat_map(|k| m.get(k))
        .copied()
        .collect();
    println!("{:?}", v);
    let s: i32 = ["a", "b"].iter().flat_map(|k| m.get(k)).sum();
    println!("{}", s);
}

fn case_flat_map_lists() {
    let v: Vec<i32> = vec![vec![1, 2], vec![3]]
        .iter()
        .flat_map(|r| r.iter().map(|x| x * 2))
        .collect();
    println!("{:?}", v);
    let w: Vec<char> = vec!["ab", "c"].iter().flat_map(|s| s.chars()).collect();
    println!("{:?}", w);
    let u: Vec<i32> = (1..4).flat_map(|n| (0..n).collect::<Vec<i32>>()).collect();
    println!("{:?}", u);
}

#[derive(Clone)]
struct Id(u32);
impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:03}", self.0)
    }
}
struct Task {
    id: Id,
    name: String,
    done: bool,
}
impl fmt::Display for Task {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}] {:>6} {:<10}|",
            if self.done { 'x' } else { ' ' },
            self.id,
            self.name
        )
    }
}
fn case_display_nested_width() {
    let t = Task {
        id: Id(7),
        name: "write".into(),
        done: true,
    };
    println!("{}", t);
    println!("{:>40}", t);
    println!("{:<8}|{:^9}|{:>5}", t.id, t.id.to_string(), Id(1));
}

enum Level {
    Info,
    Warn,
}
impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let s = match self {
            Level::Info => "INFO",
            Level::Warn => "WARN",
        };
        f.pad(s)
    }
}
struct Line(Level, String);
impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:<6}{}", self.0, self.1)
    }
}
fn case_display_pad_inner() {
    println!("{}|", Line(Level::Info, "a".into()));
    println!("{:>12}|", Line(Level::Warn, "b".into()));
    println!("{:>w$}|{:-^10}|", Level::Warn, Level::Info, w = 7);
    let v = vec![Level::Info, Level::Warn];
    for l in &v {
        println!("{:>5}", l);
    }
    println!("{}", format!("{:>6}", Level::Info).len());
}

struct P(i32);
impl fmt::Display for P {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "p{}", self.0)
    }
}
fn row<T: Display>(x: T) {
    println!("[{:>6}]", x);
}
fn case_display_generic_width() {
    row(P(1));
    row(5);
    row("ab");
    row(1.5);
}

struct Money(f64);
impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = format!("${:.*}", f.precision().unwrap_or(2), self.0);
        match f.width() {
            Some(w) => write!(f, "{:>w$}", s, w = w),
            None => write!(f, "{}", s),
        }
    }
}
fn case_display_width_and_precision() {
    println!(
        "{}|{:10}|{:.1}|{:10.3}|",
        Money(3.14159),
        Money(2.5),
        Money(9.99),
        Money(1.0)
    );
}

fn case_deque_sim() {
    let mut q: VecDeque<(u32, u32)> = (1..=4).map(|i| (i, i * 3)).collect();
    let mut order = vec![];
    while let Some((id, left)) = q.pop_front() {
        if left > 4 {
            q.push_back((id, left - 4));
        } else {
            order.push(id);
        }
        for x in q.iter_mut() {
            x.1 = x.1.saturating_sub(1).max(1);
        }
    }
    println!("{:?}", order);
}

fn double(v: &mut Vec<i32>) {
    v.iter_mut().for_each(|x| *x *= 2);
    println!("{:?}", v);
}
fn case_iter_mut_for_each_fn() {
    let mut v = vec![1, 2, 3];
    double(&mut v);
    v.iter_mut().filter(|x| **x > 2).for_each(|x| *x = 0);
    println!("{:?}", v);
}

fn case_heap_iter_order() {
    let mut h: BinaryHeap<i32> = [3, 9, 2, 7, 5, 1, 8].into_iter().collect();
    println!("{:?}", h.iter().collect::<Vec<_>>());
    h.pop();
    println!("{:?}", h);
    println!("{:?}", h.clone().into_vec());
    h.retain(|x| x % 2 == 1);
    println!("{:?}", h.iter().copied().collect::<Vec<i32>>());
    let mut o = BinaryHeap::from([4, 6, 10, 11, 12, 13]);
    h.append(&mut o);
    println!("{:?} {:?}", h, o);
}

fn median(v: &mut Vec<f64>) -> f64 {
    let m = v.len() / 2;
    let (_, x, _) = v.select_nth_unstable_by(m, |a, b| a.partial_cmp(b).unwrap());
    *x
}
fn case_select_median() {
    println!("{}", median(&mut vec![3.5, 1.0, 9.0, 2.0, 4.0]));
}

fn case_slices_group() {
    let v = [3, 1, 4, 1, 5, 9, 2, 6];
    let (a, b) = v.split_at(v.len() / 2);
    println!("{:?} {:?}", a, b);
    println!(
        "{:?}",
        v.rchunks(3)
            .map(|c| c.iter().sum::<i32>())
            .collect::<Vec<_>>()
    );
    let mut w = v.to_vec();
    w.copy_within(4.., 0);
    println!("{:?}", w);
    w.extend_from_within(..2);
    println!("{:?}", w);
    println!(
        "{:?}",
        w.split_inclusive(|x| *x == 9)
            .map(|p| p.len())
            .collect::<Vec<_>>()
    );
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    })
}
fn case_numbers_hash() {
    println!("{:016x}", fnv("hello"));
    let x = -17i32;
    println!(
        "{} {}",
        x.unsigned_abs().next_multiple_of(5),
        x.unsigned_abs().is_power_of_two()
    );
    println!(
        "{:?}",
        0xDEADBEEFu32
            .to_be_bytes()
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect::<String>()
    );
    let s: u32 = [1i32, -2, i32::MIN]
        .iter()
        .map(|v| v.unsigned_abs() % 1000)
        .sum();
    println!("{}", s);
}

fn show(d: Duration) -> String {
    let s = d.as_secs();
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        s / 3600,
        s / 60 % 60,
        s % 60,
        d.subsec_millis()
    )
}
fn case_duration_report() {
    let laps = [1.25, 63.5, 3600.0].map(Duration::from_secs_f64);
    let total: Duration = laps.iter().sum();
    println!("{} {}", show(total), show(total / laps.len() as u32));
    println!(
        "{:?} {:?}",
        laps.iter().max().unwrap(),
        laps[0].checked_sub(laps[1])
    );
    println!("{:?}", 2 * laps[0] + laps[1]);
    println!("{:.1}", laps[1].div_duration_f64(laps[0]));
}

fn case_inspect_debugging() {
    let r: Result<i32, String> = "12"
        .parse::<i32>()
        .map_err(|e| e.to_string())
        .inspect(|n| println!("got {n}"))
        .and_then(|n| {
            if n > 100 {
                Ok(n)
            } else {
                Err(format!("{n} is small"))
            }
        })
        .inspect_err(|e| println!("why: {e}"));
    println!("{:?}", r);
    let o = Some(3)
        .inspect(|x| println!("x={x}"))
        .filter(|x| *x > 5)
        .inspect(|_| println!("never"));
    println!("{:?}", o);
}

fn greet(name: impl Into<String>) -> String {
    let n: String = name.into();
    format!("hi {n}")
}
struct W {
    t: Option<String>,
    k: String,
}
fn case_into_params() {
    println!("{} {}", greet("a"), greet(String::from("b")));
    let w = W {
        t: Some("x".into()),
        k: 'k'.into(),
    };
    println!("{:?} {}", w.t, w.k);
    let mut o: Option<i32> = None;
    println!("{:?}", o);
    o = 4.into();
    println!("{:?}", o);
}

fn main() {
    case_lru_entry();
    case_entry_string_values();
    case_entry_drop_unused();
    case_entry_loop_many();
    case_entry_drop_values();
    case_first_entry_queue();
    case_retain_changes();
    case_retain_plain();
    case_graph_sets();
    case_set_op_methods_chain();
    case_parse_config();
    case_flat_map_named();
    case_flat_map_get();
    case_flat_map_lists();
    case_display_nested_width();
    case_display_pad_inner();
    case_display_generic_width();
    case_display_width_and_precision();
    case_deque_sim();
    case_iter_mut_for_each_fn();
    case_heap_iter_order();
    case_select_median();
    case_slices_group();
    case_numbers_hash();
    case_duration_report();
    case_inspect_debugging();
    case_into_params();
}
