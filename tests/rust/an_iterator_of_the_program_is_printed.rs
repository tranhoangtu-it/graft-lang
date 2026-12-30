#[derive(Debug, Clone)] struct Counter { n: u32 }
impl Iterator for Counter { type Item = u32; fn next(&mut self) -> Option<u32> { if self.n < 3 { self.n += 1; Some(self.n) } else { None } } }
fn main() { let mut c = Counter { n: 0 }; c.next(); println!("{:?}", c); println!("{:?}", c.clone().collect::<Vec<_>>()); let s: u32 = c.sum(); println!("{s}"); }
