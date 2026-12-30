use std::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};
fn main() {
    let nan = f64::NAN;
    let a: VecDeque<f64> = VecDeque::from(vec![1.0, nan]);
    let b: VecDeque<f64> = VecDeque::from(vec![1.0, 2.0]);
    let c: VecDeque<f64> = VecDeque::from(vec![0.5, nan]);
    println!("{} {} {} {}", a < b, a <= b, a > b, a >= b);
    println!("{} {} {} {}", a <= a, a >= a, c < a, c <= a);
    println!("{:?} {:?} {:?}", a.partial_cmp(&b), c.partial_cmp(&a), b.partial_cmp(&b));
    let mut m: BTreeMap<u8, f64> = BTreeMap::new();
    m.insert(1, nan);
    let mut n = m.clone();
    n.insert(1, 3.0);
    println!("{} {} {} {}", m < n, m <= n, m >= n, m <= m);
    n.insert(0, 1.0);
    println!("{} {} {:?}", n < m, n <= m, n.partial_cmp(&m));
    let d1: VecDeque<i32> = (1..4).collect();
    let d2: VecDeque<i32> = vec![1, 2, 4].into_iter().collect();
    println!("{} {} {} {:?}", d1 < d2, d1 <= d1, d2 > d1, d1.cmp(&d2));
    let s1: BTreeSet<&str> = ["a", "b"].into_iter().collect();
    let s2: BTreeSet<&str> = ["a", "c"].into_iter().collect();
    println!("{} {} {:?}", s1 < s2, s1 >= s2, s1.cmp(&s1));
    let h: BinaryHeap<(u8, char)> = vec![(1, 'a'), (3, 'c'), (2, 'b')].into_iter().collect();
    println!("{:?}", h.peek());
    println!("{:?}", h.into_sorted_vec());
    let wrapped = vec![a.clone(), b.clone()];
    println!("{} {}", wrapped <= wrapped.clone(), (1, a.clone()) <= (1, a.clone()));
}
