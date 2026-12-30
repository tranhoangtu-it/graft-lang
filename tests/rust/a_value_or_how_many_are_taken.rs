use std::cell::{Cell, RefCell};
use std::collections::*;
use std::rc::Rc;

// `set.take(x)` takes the value `x` out, and `iterator.take(n)` is about the first `n`.
fn main() {
    lent_value();
    in_a_method();
    in_a_loop();
    a_name_used_before();
    a_name_bound_later();
    nothing_taken();
    one_of_two();
    a_pair_of_iterators();
    out_of_a_block();
    another_name();
    both_and_doubled();
    of_two_sets();
    of_a_field();
    of_a_size();
    of_a_parameter();
}

fn lent_value() {
    let mut s = BTreeSet::from([1, 2, 3]);
    let k = 3;
    let x = &k;
    let v: Vec<i32> = s.take(x).into_iter().collect();
    println!("{:?} {:?}", v, s);
}

struct SInAMethod {
    free: BTreeSet<i32>,
}
impl SInAMethod {
    fn cut(&mut self, x: &i32) -> Vec<i32> {
        self.free.take(x).into_iter().collect()
    }
}
fn in_a_method() {
    let mut s = SInAMethod {
        free: BTreeSet::from([1, 2, 3]),
    };
    println!("{:?}", s.cut(&3));
    println!("{:?}", s.free);
}

fn in_a_loop() {
    let mut s = BTreeSet::from([1, 2, 3]);
    for x in &[3, 9] {
        let v: Vec<i32> = s.take(x).into_iter().collect();
        println!("{:?} {:?}", v, s);
    }
}

fn a_name_used_before() {
    let mut sets: Vec<BTreeSet<i32>> = vec![[1, 2, 5].into(), [2, 5, 7].into()];
    let two = 2;
    let x = &two;
    let s = sets[0].iter();
    println!("{}", s.sum::<i32>());
    for s in sets.iter_mut() {
        println!("{:?}", s.take(x));
    }
    println!("{:?}", sets);
}

fn a_name_bound_later() {
    let v = vec![3, 4, 5];
    let it = v.iter();
    println!("{}", it.count());
    let mut o: Option<BTreeSet<i32>> = Some(BTreeSet::from([1, 2, 3]));
    let two = 2;
    let x = &two;
    if let Some(it) = o.as_mut() {
        println!("{:?}", it.take(x));
    }
    println!("{:?}", o);
}

fn nothing_taken() {
    let mut s: HashSet<i32> = HashSet::from([7]);
    let k = 1;
    let v = s.take(&k).into_iter().collect::<Vec<_>>();
    println!("{:?} {:?}", v, s);
}

fn one_of_two() {
    let s: BTreeSet<i32> = (1..9).collect();
    let t: BTreeSet<i32> = (5..12).collect();
    let n = 2usize;
    let up = s.len() > 3;
    let it = if up { s.iter() } else { t.iter() };
    println!("{:?}", it.take(n).collect::<Vec<_>>());
}

fn a_pair_of_iterators() {
    let s: BTreeSet<i32> = (1..9).collect();
    let t: BTreeSet<i32> = (5..12).collect();
    let n = 2usize;
    let up = s.len() > 3;
    let (a, b) = (s.iter(), t.iter());
    println!(
        "{:?} {:?}",
        a.take(n).collect::<Vec<_>>(),
        b.take(n).collect::<Vec<_>>()
    );
}

fn out_of_a_block() {
    let s: BTreeSet<i32> = (1..9).collect();
    let t: BTreeSet<i32> = (5..12).collect();
    let n = 2usize;
    let up = s.len() > 3;
    let it = {
        let q = &s;
        q.iter()
    };
    println!("{:?}", it.take(n).collect::<Vec<_>>());
}

fn another_name() {
    let s: BTreeSet<i32> = (1..9).collect();
    let t: BTreeSet<i32> = (5..12).collect();
    let n = 2usize;
    let up = s.len() > 3;
    let it = s.iter();
    let it = it.skip(1);
    println!("{:?}", it.take(n).collect::<Vec<_>>());
    let w = s.iter();
    let w2 = w;
    println!("{:?}", w2.take(n).collect::<Vec<_>>());
}

fn both_and_doubled() {
    let s: BTreeSet<i32> = (1..9).collect();
    let t: BTreeSet<i32> = (5..12).collect();
    let n = 2usize;
    let up = s.len() > 3;
    let both = s.intersection(&t);
    println!("{:?}", both.take(n).map(|x| x * 2).collect::<Vec<_>>());
}

fn of_two_sets() {
    let a: BTreeSet<i32> = (1..8).collect();
    let b: BTreeSet<i32> = (4..12).collect();
    let n = 2;
    let u = a.union(&b);
    println!("{:?}", u.take(n).collect::<Vec<_>>());
}

struct SOfAField {
    ids: BTreeSet<i32>,
    n: usize,
}
impl SOfAField {
    fn cut(&mut self, x: &i32) -> Option<i32> {
        self.ids.take(x)
    }
    fn some(&self) -> Vec<i32> {
        let it = self.ids.iter();
        it.take(self.n).copied().collect()
    }
    fn both(&self, o: &BTreeSet<i32>, n: usize) -> Vec<i32> {
        let u = self.ids.union(o);
        u.take(n).cloned().collect()
    }
}
fn of_a_field() {
    let mut s = SOfAField {
        ids: (1..9).collect(),
        n: 3,
    };
    println!("{:?} {:?}", s.cut(&2), s.cut(&20));
    println!("{:?} {:?}", s.some(), s.both(&BTreeSet::from([0, 2]), 4));
}

fn of_a_size() {
    let mut s = BTreeSet::from([1usize, 2, 3, 4]);
    let k = 2usize;
    let r = &k;
    println!("{:?} {:?}", s.take(r), s);
    let it = s.iter();
    println!("{:?}", it.take(k).collect::<Vec<_>>());
    let mut it = s.iter();
    it.next();
    println!("{:?}", it.take(k).collect::<Vec<_>>());
    for x in [3usize, 9].iter() {
        println!("{:?}", s.take(x));
    }
    println!("{:?}", s);
}

fn first(s: &BTreeSet<usize>, n: &usize) -> Vec<usize> {
    let it = s.iter();
    it.take(*n).copied().collect()
}
fn of_a_parameter() {
    let mut s: HashSet<usize> = HashSet::from([5]);
    for n in vec![4, 5] {
        println!("{:?}", s.take(&n));
    }
    println!("{:?} {:?}", s, first(&BTreeSet::from([7, 8, 9]), &2));
}
