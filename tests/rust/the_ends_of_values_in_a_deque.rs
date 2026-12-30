use std::collections::{LinkedList, VecDeque};
#[derive(Debug)]
struct D(i32);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn filled() -> VecDeque<D> {
    let mut d = VecDeque::new();
    for i in 0..3 { d.push_back(D(i)); }
    for i in 10..13 { d.push_front(D(i)); }
    d
}
struct Holder { q: VecDeque<D>, n: i32 }
fn main() {
    { let d = filled(); println!("{:?}", d); }
    println!("--");
    { let mut d = filled(); d.truncate(4); println!("cut {}", d.len()); }
    println!("--");
    { let mut d = filled(); d.clear(); println!("clear {}", d.len()); d.push_front(D(5)); d.push_back(D(6)); }
    println!("--");
    { let mut d = filled(); d.retain(|x| x.0 % 2 == 0); println!("{:?}", d); }
    println!("--");
    { let mut d = filled(); if let Some(x) = d.remove(1) { println!("took {:?}", x); } d.insert(2, D(77)); d.swap(0, 1); println!("{:?}", d); }
    println!("--");
    { let mut d = filled(); d.rotate_left(2); println!("{:?}", d); let tail = d.split_off(3); println!("{:?} {:?}", d, tail); }
    println!("--");
    { let mut d = filled(); let gone: Vec<D> = d.drain(1..3).collect(); println!("{:?}", gone); }
    println!("--");
    { let h = Holder { q: filled(), n: 1 }; println!("{}", h.n + h.q.len() as i32); }
    println!("--");
    { let mut v = vec![filled(), filled()]; v[1].pop_front(); v.pop(); println!("popped"); }
    let mut l = LinkedList::new();
    l.push_front(D(1)); l.push_front(D(2)); l.push_back(D(3));
    while let Some(x) = l.pop_front() { println!("{:?}", x); if x.0 == 1 { break; } }
}
