// Operators and conversions work on the value where a function gives a place.
use std::collections::{BTreeMap, HashMap};
use std::ops::{Mul, MulAssign};

struct Counter {
    n: u32,
}

impl Counter {
    fn at(&mut self) -> &mut u32 {
        &mut self.n
    }
}

type Scale = i64;

#[derive(Debug, Clone, Copy)]
struct Size {
    v: i64,
    how: char,
}

impl Mul<Scale> for Size {
    type Output = Size;
    fn mul(self, k: Scale) -> Size {
        Size { v: self.v * k, how: 'n' }
    }
}

impl MulAssign<Scale> for Size {
    fn mul_assign(&mut self, k: Scale) {
        self.v *= k;
        self.how = 'a';
    }
}

fn main() {
    let mut seen: HashMap<u32, bool> = HashMap::new();
    for x in [1u32, 2, 1] {
        if !*seen.entry(x).or_insert(false) {
            println!("new {}", x);
        }
        seen.insert(x, true);
    }
    let mut done: BTreeMap<u32, bool> = BTreeMap::new();
    let mut rounds = 0;
    while !*done.entry(1).or_insert(false) && rounds < 5 {
        rounds += 1;
        done.insert(1, true);
    }
    println!("{}", rounds);

    let mut m: BTreeMap<u32, u32> = BTreeMap::from([(2, 300)]);
    println!("{} {}", *m.entry(1).or_insert(3) as f64 / 2.0, *m.entry(2).or_insert(1) as u8);
    println!("{} {}", f64::from(*m.entry(2).or_insert(1)), *m.entry(2).or_insert(1) as i64 - 301);
    if *m.entry(3).or_insert(5) == 5 && *m.entry(3).or_insert(6) < 6 {
        println!("five {}", m.len());
    }
    let mut price: BTreeMap<&str, f64> = BTreeMap::from([("tea", 6.5)]);
    println!("{}", *price.entry("tea").or_insert(1.0) * 2.0);
    println!("{} {}", -*price.entry("tea").or_insert(1.0), *price.entry("tea").or_insert(1.0) as u32);
    let mut letters: BTreeMap<u32, char> = BTreeMap::from([(2, 'a')]);
    println!("{}", *letters.entry(2).or_insert('b') as u32);
    let mut wide: BTreeMap<u32, u128> = BTreeMap::new();
    println!("{}", *wide.entry(2).or_insert(1 << 100) + 1);
    println!("{} {}", m.iter_mut().count(), m.iter_mut().skip(1).count());

    let mut o: Option<bool> = None;
    if !*o.get_or_insert(true) {
        println!("not");
    }
    let mut n: Option<u32> = None;
    if *n.get_or_insert(3) == 3 {
        println!("{:?} {:?}", o, n);
    }
    let mut c = Counter { n: 3 };
    if c.at() == &3 {
        println!("{} {}", *c.at() + 1, -(*c.at() as i32));
    }
    let mut v = vec![true, false];
    if !*v.iter_mut().max().unwrap() {
        println!("none is true");
    }

    // The function for `*` and the one for `*=` are told apart where a number is on the right.
    let mut x = Size { v: 7, how: '.' };
    x = x * 2;
    println!("{:?}", x);
    x *= 2;
    println!("{:?}", x);
    let mut i = 1;
    i = i * 3;
    println!("{}", i);
}
