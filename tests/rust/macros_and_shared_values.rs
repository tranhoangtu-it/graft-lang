use std::rc::Rc; use std::cell::RefCell; use std::collections::HashMap;
macro_rules! shared { ($e:expr) => { Rc::new(RefCell::new($e)) }; }
macro_rules! clone { ($($v:ident),+ => $b:expr) => {{ $(let $v = $v.clone();)+ $b }}; }
macro_rules! entry { ($m:expr, $k:expr, $v:expr) => { *$m.entry($k).or_insert(0) += $v }; }
macro_rules! group { ($it:expr, |$x:ident| $k:expr) => {{ let mut m: HashMap<_, Vec<_>> = HashMap::new(); for $x in $it { m.entry($k).or_default().push($x); } let mut v: Vec<_> = m.into_iter().collect(); v.sort(); v }}; }
fn main() {
    let c = shared!(vec![1, 2]);
    let d = clone!(c => { c.borrow_mut().push(3); let n = c.borrow().len(); n });
    println!("{} {:?} {}", d, c.borrow(), Rc::strong_count(&c));
    let mut m: HashMap<String, i32> = HashMap::new();
    for w in "a b a".split(' ') { entry!(m, w.to_string(), 1); }
    println!("{} {}", m["a"], m["b"]);
    println!("{:?}", group!(vec![1, 2, 3, 4, 5], |n| n % 2));
}
