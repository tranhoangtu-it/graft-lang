use std::collections::VecDeque;
fn bump(d: &mut VecDeque<i32>) { for x in d { *x += 1; } }
fn bump2(d: &mut VecDeque<i32>) { for x in d.iter_mut() { *x *= 2; } }
fn total(d: &VecDeque<i32>) -> i32 { let mut t = 0; for x in d { t += x; } t }
struct S { q: VecDeque<String> }
impl S { fn shout(&mut self) { for s in &mut self.q { s.push('!'); } for s in self.q.iter_mut() { *s = s.to_uppercase(); } } }
fn main() {
    let mut d: VecDeque<i32> = (1..6).collect();
    d.push_front(0); d.push_front(-1);
    bump(&mut d); bump2(&mut d);
    println!("{:?} {}", d, total(&d));
    d.rotate_right(2); println!("{:?}", d);
    d.rotate_left(3); println!("{:?}", d);
    d.truncate(5); d.resize(7, 9); println!("{:?}", d);
    d.insert(1, 100); d.swap(0, 6); let r = d.remove(3); println!("{:?} {:?}", d, r);
    println!("{:?}", d.drain(..2).collect::<Vec<_>>());
    let back = d.split_off(2); println!("{:?} {:?}", d, back);
    d.extend(back.iter().map(|x| x + 1)); println!("{:?}", d);
    for (i, x) in d.iter_mut().enumerate() { *x += i as i32; }
    println!("{:?} {:?}", d, d.iter().rev().collect::<Vec<_>>());
    d.make_contiguous().sort(); println!("{:?}", d);
    let mut s = S { q: VecDeque::from(vec!["a".to_string(), "b".to_string()]) };
    s.q.push_front("z".to_string()); s.shout(); println!("{:?}", s.q);
    d.clear(); println!("{:?} {}", d, d.is_empty());
    for x in d { println!("{x}"); }
}
