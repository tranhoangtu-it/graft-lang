struct Ring<T, const N: usize> { items: Vec<T>, start: usize }
impl<T: Clone + std::fmt::Debug, const N: usize> Ring<T, N> {
    fn new() -> Self { Ring { items: Vec::with_capacity(N), start: 0 } }
    fn push(&mut self, x: T) { if self.items.len() < N { self.items.push(x); } else { self.items[self.start] = x; self.start = (self.start + 1) % N; } }
    fn all(&self) -> Vec<T> { let mut v = Vec::new(); for i in 0..self.items.len() { v.push(self.items[(self.start + i) % N].clone()); } v }
}
struct Fixed<const N: usize> { data: [u8; N], len: usize }
impl<const N: usize> Fixed<N> { fn new() -> Self { Self { data: [0; N], len: 0 } } fn put(&mut self, b: u8) -> bool { if self.len == N { return false; } self.data[self.len] = b; self.len += 1; true } }
fn sum<const N: usize>(a: [i32; N]) -> i32 { let mut s = 0; for i in 0..N { s += a[i]; } s }
fn dot<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 { (0..N).map(|i| a[i] * b[i]).sum() }
fn chunks<const W: usize>(v: &[i32]) -> Vec<i32> { v.chunks(W).map(|c| c.iter().sum()).collect() }
fn main() {
    let mut r: Ring<i32, 3> = Ring::new();
    for i in 0..5 { r.push(i); }
    println!("{:?}", r.all());
    let mut q = Ring::<String, 2>::new(); q.push("a".into()); q.push("b".into()); q.push("c".into());
    println!("{:?}", q.all());
    let mut f = Fixed::<2>::new(); println!("{} {} {} {:?}", f.put(1), f.put(2), f.put(3), f.data);
    println!("{} {}", sum([1, 2, 3]), sum([4; 5]));
    println!("{}", dot(&[1.0, 2.0], &[3.0, 4.0]));
    println!("{:?} {:?}", chunks::<2>(&[1, 2, 3]), chunks::<3>(&[1, 2, 3]));
}

