// `&mut *place` and `(*place).push(x)` change what is there.
use std::collections::BTreeMap;
fn main() {
    let mut v = vec![vec![1, 2], vec![3]];
    (*v.last_mut().unwrap()).push(4);
    let x = &mut *v.first_mut().unwrap();
    x.push(9);
    println!("{:?}", v);
    let mut m: BTreeMap<u8, Vec<i32>> = BTreeMap::new();
    (*m.entry(1).or_insert(vec![1])).push(2);
    (*m.entry(1).or_default()).push(3);
    (*m.entry(2).or_default()).push(3);
    let y = &mut *m.entry(3).or_default();
    y.push(1);
    let z = m.entry(4).or_default();
    *z = vec![7];
    println!("{:?}", m); println!("{}", (*m.entry(1).or_insert(vec![])).len());
    println!("{} {}", (*m.entry(6).or_default()).len(), m.len());
    let mut n: BTreeMap<u8, i64> = BTreeMap::new();
    println!("{}", (*n.entry(2).or_default()).max(3));
    (*n.entry(3).or_default()) += 2;
    println!("{:?}", n);
    let mut w = (*m.entry(5).or_insert(vec![8])).clone();
    w.push(1);
    println!("{:?} {:?}", w, m[&5]);
}
