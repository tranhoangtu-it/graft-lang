use std::collections::HashMap;
#[derive(Debug, Clone, Default)]
struct Item { id: u32, qty: u16, price: f64 }
struct Store { items: Vec<Item>, by_id: HashMap<u32, usize>, limit: u8 }
impl Store {
    fn new(limit: &str) -> Self { Self { items: Vec::new(), by_id: HashMap::new(), limit: limit.parse().unwrap_or(10) } }
    fn load(&mut self, text: &str) -> usize {
        let mut bad = 0;
        for line in text.lines() {
            let f: Vec<&str> = line.split(',').map(str::trim).collect();
            if f.len() != 3 { bad += 1; continue; }
            let id = match f[0].parse() { Ok(n) => n, Err(_) => { bad += 1; continue; } };
            let qty = f[1].parse().unwrap_or(0);
            let price = f[2].parse().unwrap_or(0.0);
            self.by_id.insert(id, self.items.len());
            self.items.push(Item { id, qty, price });
        }
        bad
    }
    fn get(&self, id: &str) -> Option<&Item> { let i = self.by_id.get(&id.parse().ok()?)?; self.items.get(*i) }
    fn take(&mut self, id: &str, n: &str) -> Result<u16, String> {
        let id: u32 = id.parse().map_err(|e| format!("id: {e}"))?;
        let n = n.parse().map_err(|e| format!("count: {e}"))?;
        let at = *self.by_id.get(&id).ok_or("no such item")?;
        let item = &mut self.items[at];
        if item.qty < n { return Err(format!("only {}", item.qty)); }
        item.qty -= n;
        Ok(item.qty)
    }
}
fn grid(s: &str) -> Vec<Vec<i32>> { s.lines().map(|l| l.split_whitespace().map(|x| x.parse().unwrap_or(-1)).collect()).collect() }
fn main() {
    let mut s = Store::new("300");
    println!("{} {}", s.limit, Store::new("7").limit);
    println!("{}", s.load("1, 70000, 1.5\n2, 5, x\n-3, 1, 1\n5000000000,1,1\n4,40,2\nx"));
    println!("{:?}", s.items);
    println!("{:?} {:?} {:?}", s.get("2"), s.get("300").is_none(), s.get("-1").is_none());
    println!("{:?} {:?} {:?} {:?} {:?}", s.take("2", "3"), s.take("2", "3"), s.take("2", "-3"), s.take("x", "3"), s.take("2", "70000"));
    println!("{:?}", grid("1 2 x\n3000000000 -4"));
    let index = "1".parse().unwrap_or(0); println!("{:?}", s.items[index].id);
    let n = "-1".parse().unwrap_or(0); println!("{:?}", s.items.get(n).map(|i| i.id));
    let steps = "-2".parse().unwrap_or(2); let mut v = vec![1, 2, 3, 4]; v.truncate(steps); println!("{v:?}");
    let at = "-2".parse().unwrap_or(1); v.insert(at, 9); println!("{v:?}"); v.swap(at, 0); println!("{v:?}"); println!("{:?}", v.split_at(at));
    let w = "-5".parse().unwrap_or(3); println!("{:>w$}|{:>1$}", 7, w);
    println!("{}", &"hello"["-1".parse().unwrap_or(1)..]);
    let k = "-1".parse().unwrap_or(2); println!("{:?} {:?}", "hello".chars().nth(k), "a,b,c,d".splitn(k, ',').count());
    let e = "-1".parse().unwrap_or(3); println!("{} {} {}", 2i64.pow(e), 1u8 << e, 256u32 >> e);
    let years: HashMap<_, _> = "a:2020,b:x".split(',').filter_map(|p| p.split_once(':')).map(|(k, v)| (k, v.parse().unwrap_or(1900u16))).collect(); let mut y: Vec<_> = years.iter().collect(); y.sort(); println!("{y:?}");
}
