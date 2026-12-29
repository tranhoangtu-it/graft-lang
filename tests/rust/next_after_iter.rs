struct Counter { n: u32 }
impl Counter { fn next(&mut self, by: u32) -> u32 { self.n += by; self.n } }
fn main() {
    let words = vec!["a", "b", "c"];
    let mut it = words.iter();
    let more = vec![1u32, 2, 3];
    for (i, m) in more.iter().enumerate() {
        println!("{} {} {:?}", i, m, it.next());
    }
    let mut it = words.iter();
    let s = more.iter().next().unwrap() + it.next().unwrap().len() as u32;
    println!("{} {:?}", s, it.next());
    let mut c = Counter { n: 0 };
    for (i, m) in more.iter().enumerate() { println!("{} {}", c.next(*m), i); }
    let mut parts = "x y z".split(' ');
    let total: u32 = more.iter().sum();
    println!("{} {:?} {:?} {:?}", total, parts.next(), parts.next(), parts.next());
    let a = more.iter().map(|x| x + 1).max();
    println!("{:?} {:?}", a, parts.next());
}

