use std::cell::{Cell, RefCell};
use std::collections::*;
use std::rc::Rc;
fn say(s: &str, n: i64) -> i64 { println!("{s}{n}"); n }
struct D(i64);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum E { A, B(i64), C { x: i64 } }
struct Up { n: i64 }
impl Iterator for Up { type Item = i64; fn next(&mut self) -> Option<i64> { self.n += 1; if self.n > 5 { None } else { println!("next {}", self.n); Some(self.n) } } }
fn main() {
    let ds: Vec<D> = (1..5).map(D).collect();
    println!("{:?}", ds.iter().map(|d| say("d", d.0)).filter(|x| x % 2 == 0).next());
    println!("{}", ds.iter().filter(|d| say("f", d.0) > 2).count());
    println!("{:?}", ds.iter().filter(|d| say("f", d.0) > 1).map(|d| d.0 * 2).max());
    let made: Vec<i64> = (1..4).map(|x| D(x)).map(|d| say("m", d.0)).collect();
    println!("{made:?}");
    println!("{:?}", (1..4).map(|x| D(x)).find(|d| say("m", d.0) == 2).map(|d| d.0));
    println!("{:?}", Up { n: 0 }.map(|x| say("u", x)).zip(vec![1, 2]).last());
    println!("{:?}", Up { n: 2 }.filter(|x| say("u", *x) > 3).max());
    println!("{:?}", vec![1, 2, 3].iter().map(|x| say("v", *x)).zip(Up { n: 3 }).collect::<Vec<_>>());
    let es = vec![E::B(3), E::A, E::C { x: 2 }];
    println!("{:?}", es.iter().map(|e| { println!("{e:?}"); e.clone() }).max());
    println!("{:?}", es.iter().filter_map(|e| match e { E::B(n) => Some(say("b", *n)), E::C { x } => Some(say("c", *x)), E::A => None }).last());
    let log = RefCell::new(Vec::new());
    let c = Cell::new(1);
    let r: Vec<i64> = (0..6).map(|x| { log.borrow_mut().push(x); c.set(c.get() * 2); x }).filter(|x| c.get() > 4 && x % 2 == 1).take(2).collect();
    println!("{r:?} {:?} {}", log.borrow(), c.get());
    let shared = Rc::new(5);
    println!("{:?}", (0..3).map(|_| Rc::clone(&shared)).map(|r| Rc::strong_count(&r)).collect::<Vec<_>>());
    println!("{:?}", (0..3).map(|_| Rc::clone(&shared)).take(2).map(|r| Rc::strong_count(&r)).last());
    let mut state = 7u64;
    let rolls: Vec<u64> = (0..9).map(|_| { state = state * 1103515245 % 2147483648; state % 6 }).take(5).collect();
    println!("{rolls:?} {state}");
    let mut it = vec![3, 1, 2].into_iter().map(|x| x * 2);
    println!("{:?} {:?}", it.next(), it.next());
    let words = vec!["apple", "bob", "cat"];
    let lens: BTreeMap<&str, usize> = words.iter().map(|w| { println!("{w}"); (*w, w.len()) }).filter(|(_, n)| { println!("{n}"); *n == 3 }).collect();
    println!("{lens:?}");
    let s: HashSet<usize> = words.iter().map(|w| w.len()).collect();
    println!("{}", s.len());
    let joined = words.iter().map(|w| { println!("j{w}"); w.to_uppercase() }).map(|w| { println!("k{w}"); w + "." }).collect::<Vec<String>>().join("-");
    println!("{joined}");
    let (a, b): (Vec<i64>, Vec<i64>) = (1..4).map(|x| (say("a", x), say("b", x * x))).filter(|(a, _)| say("c", *a) != 2).unzip();
    println!("{a:?} {b:?}");
    println!("{:?}", (1..=3).flat_map(|x| (0..x).map(move |y| { println!("{x}{y}"); x * y })).filter(|z| z % 2 == 0).nth(2));
    println!("{:?}", [1.5f64, 0.5, 2.5].iter().map(|x| { println!("{x}"); x * 2.0 }).fold(f64::MIN, |a, b| { println!("{a} {b}"); a.max(b) }));
    println!("{:?}", [3u8, 200, 100].iter().map(|x| { println!("{x}"); x.checked_add(100) }).collect::<Option<Vec<u8>>>());
    println!("{:?}", (1..=5u128).map(|x| { println!("{x}"); x * x }).find(|x| *x > 8));
}

