use std::collections::HashMap;
use std::io::{self, BufRead, Read};
struct Args { n: u8, k: i16 }
impl Args {
    fn new(a: &[&str]) -> Self { Args { n: a.first().and_then(|s| s.parse().ok()).unwrap_or(5), k: a.get(1).map(|s| s.parse().unwrap_or(-1)).unwrap_or(7) } }
    fn with(mut self, n: u8) -> Self { self.n = n; self }
    fn grow(&mut self, by: &str) { self.k += by.parse().unwrap_or(1); }
}
fn limits(s: &str, low: u8, high: u8) -> u8 { s.parse().unwrap_or(low).clamp(low, high) }
fn first(s: &str) -> u8 { let mut it = s.split('-').map(|p| p.parse().unwrap_or(1)); let a = it.next().unwrap_or(2); let b = it.next().unwrap_or(3); if a > b { a } else { b } }
fn tri(s: &str) -> (u8, i8, u16) { let v = s.parse().unwrap_or(1); let w = s.parse().unwrap_or(2); (v, w, s.parse().unwrap_or(3)) }
fn arr(s: &str) -> [u8; 3] { let mut out = [0; 3]; for (i, p) in s.split('.').enumerate().take(3) { out[i] = p.parse().unwrap_or(7); } out }
fn vecs(s: &str) -> Vec<i8> { let mut out = Vec::new(); for p in s.split('.') { out.push(p.parse().unwrap_or(-7)); } out }
fn block(s: &str) -> u8 { let n = { let t = s.trim(); t.parse().unwrap_or(4) }; n }
fn cond(s: &str) -> u16 { if s.len() > 3 { s.parse().unwrap_or(1) } else { match s.len() { 0 => 0, _ => s.parse().unwrap_or(2) } } }
fn looped(s: &str) -> u8 { let mut last = 0; let mut n = 0; while n < 3 { last = s.parse().unwrap_or(n + 1); n += 1; } last }
fn shadow(s: &str) -> u8 { let n = s.parse().unwrap_or(0); let n = n + 1; let n = n * 2; n }
fn count(s: &str) -> usize { let mut c = 0; for p in s.split(',') { let v = p.parse().unwrap_or(0); if v > 3u8 { c += 1; } } c }
fn table(s: &str) -> HashMap<String, u8> { let mut m = HashMap::new(); for p in s.split(',') { *m.entry(p.to_string()).or_insert(0) += p.parse().unwrap_or(1); } m }
fn generic<T: std::str::FromStr>(s: &str, d: T) -> T { s.parse().unwrap_or(d) }
fn main() {
    for s in ["300", "-5", "7", "", "70000", "1.300.-9", "4,300,-1", "10-300"] {
        let mut a = Args::new(&[s, s]).with(limits(s, 3, 200)); a.grow(s); a.grow("40000");
        println!("{} {} {} {:?} {:?} {:?} {} {} {} {} {}", a.n, a.k, first(s), tri(s), arr(s), vecs(s), block(s), cond(s), looped(s), shadow(s).wrapping_add(1), count(s));
        let made = table(s); let mut t: Vec<_> = made.into_iter().collect(); t.sort(); println!("{t:?}");
        println!("{} {} {}", generic(s, 1u8), generic(s, -1i8), generic(s, 5));
        let x: u8 = generic(s, 9); println!("{x}");
    }
    let mut line = String::new(); io::stdin().read_line(&mut line).unwrap();
    let n: u8 = line.trim().parse().unwrap_or(3);
    println!("{n}");
    let port = std::env::var("NO_SUCH_THING").ok().and_then(|p| p.parse().ok()).unwrap_or(8080); let p: u16 = port; println!("{p}");
    let port: u16 = std::env::args().nth(9).and_then(|p| p.parse().ok()).unwrap_or(8081); println!("{port}");
    let threshold = 200u8; let hits = ["100", "201", "300"].iter().filter(|s| s.parse().unwrap_or(0) > threshold).count(); println!("{hits}");
    let mut items = vec!["10", "9", "300", "x"]; items.sort_by_key(|s| s.parse().unwrap_or(0u8)); println!("{items:?}");
    let any = ["300"].iter().any(|s| s.parse().unwrap_or(0) == 44u8); println!("{any}");
    let sum: u8 = ["100", "300", "20"].iter().filter_map(|s| s.parse::<u8>().ok()).sum(); println!("{sum}");
    let nested: Option<Option<u8>> = Some("300".parse().ok()); println!("{nested:?}");
    let e = "300".parse().unwrap_or(0) as u16 + 5; println!("{e}");
    let bits = 1u32 << "3".parse().unwrap_or(0); println!("{bits}");
    let neg: i32 = -"5".parse().unwrap_or(0); println!("{neg}");
    let cmp = "300".parse().unwrap_or(0).cmp(&5u8); println!("{cmp:?}");
}


