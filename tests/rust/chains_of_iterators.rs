use std::collections::{BTreeMap, HashMap, HashSet};
struct Fib { a: u64, b: u64 }
impl Iterator for Fib { type Item = u64; fn next(&mut self) -> Option<u64> { let r = self.a; self.a = self.b; self.b += r; Some(r) } }
fn primes(limit: usize) -> Vec<usize> {
    let mut sieve = vec![true; limit + 1];
    sieve[0] = false; if limit >= 1 { sieve[1] = false; }
    let mut i = 2;
    while i * i <= limit { if sieve[i] { for j in (i * i..=limit).step_by(i) { sieve[j] = false; } } i += 1; }
    sieve.iter().enumerate().filter(|(_, &p)| p).map(|(i, _)| i).collect()
}
#[derive(Debug, Clone)] struct Emp { name: &'static str, dept: &'static str, pay: u32, age: u8 }
fn average<I>(it: I) -> Option<f64> where I: IntoIterator<Item = f64> {
    let (n, s) = it.into_iter().fold((0, 0.0), |(n, s), x| (n + 1, s + x));
    if n == 0 { None } else { Some(s / n as f64) }
}
fn main() {
    println!("{:?}", Fib { a: 0, b: 1 }.take_while(|&x| x < 100).filter(|x| x % 2 == 0).collect::<Vec<_>>());
    println!("{:?}", Fib { a: 0, b: 1 }.skip(5).step_by(3).take(4).collect::<Vec<u64>>());
    println!("{:?}", primes(30));
    let staff = vec![Emp { name: "Ann", dept: "dev", pay: 90, age: 31 }, Emp { name: "Bob", dept: "ops", pay: 70, age: 45 }, Emp { name: "Cid", dept: "dev", pay: 110, age: 28 }, Emp { name: "Dee", dept: "ops", pay: 65, age: 39 }];
    let mut by: BTreeMap<&str, Vec<&Emp>> = BTreeMap::new();
    for e in &staff { by.entry(e.dept).or_default().push(e); }
    for (d, es) in &by {
        let total: u32 = es.iter().map(|e| e.pay).sum();
        let oldest = es.iter().max_by_key(|e| e.age).map(|e| e.name).unwrap();
        println!("{d}: total {total}, avg {:.1}, oldest {oldest}, names {:?}", total as f64 / es.len() as f64, es.iter().map(|e| e.name).collect::<Vec<_>>());
    }
    let (young, old): (Vec<&Emp>, Vec<&Emp>) = staff.iter().partition(|e| e.age < 35);
    println!("{} {}", young.len(), old.len());
    println!("{:?} {:?}", average(staff.iter().map(|e| e.pay as f64)), average(vec![]));
    let lookup: HashMap<_, _> = staff.iter().map(|e| (e.name, e.pay)).collect();
    println!("{:?}", lookup.get("Cid"));
    let names: HashSet<char> = staff.iter().flat_map(|e| e.name.chars()).filter(|c| c.is_lowercase()).collect();
    let mut ns: Vec<_> = names.into_iter().collect(); ns.sort_unstable_by(|a, b| b.cmp(a));
    println!("{}", ns.iter().collect::<String>());
    let mut it = (1..=3).into_iter().chain(5..7).rev().peekable();
    while let Some(x) = it.next() { print!("{}{}", x, if it.peek().is_some() { "," } else { "\n" }); }
    let nested: Vec<Vec<i32>> = (1..4).map(|i| (0..i).map(|j| i * j).collect()).collect();
    println!("{:?} {}", nested, nested.iter().map(|v| v.iter().sum::<i32>()).max().unwrap());
    let text = "a=1&b=2&c";
    let kv: Vec<(String, Option<String>)> = text.split('&').map(|p| { let mut s = p.splitn(2, '='); (s.next().unwrap().to_string(), s.next().map(String::from)) }).collect();
    println!("{:?}", kv);
    let mut v = vec![3, 1, 2];
    v.iter_mut().enumerate().for_each(|(i, x)| *x += i as i32 * 10);
    println!("{:?} {:?}", v, v.iter().rev().skip_while(|x| **x > 11).collect::<Vec<_>>());
    println!("{:?}", v.iter().zip("abc".chars()).map(|(n, c)| format!("{c}{n}")).collect::<Vec<_>>().concat());
    let total = (1..=10).filter(|n| n % 3 == 0).map(|n| n * n).inspect(|n| print!("[{}]", n)).sum::<i32>();
    println!(" {}", total);
    println!("{:?}", ["1", "2", "x"].iter().map(|s| s.parse::<i32>()).filter_map(Result::ok).collect::<Vec<_>>());
    println!("{:?}", ["b", "a", "c"].iter().copied().min_by(|a, b| a.cmp(b)));
}
