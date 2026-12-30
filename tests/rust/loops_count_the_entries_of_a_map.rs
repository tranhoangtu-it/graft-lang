use std::collections::{BTreeMap, BinaryHeap, HashMap};

/// Three words, each with a list.
fn b() -> BTreeMap<String, Vec<u32>> {
    let mut m = BTreeMap::new();
    m.insert("a".to_string(), vec![1, 2]);
    m.insert("b".to_string(), vec![3]);
    m.insert("c".to_string(), vec![]);
    m
}

/// Three numbers, each with a pair.
fn n() -> BTreeMap<u32, (u32, u32)> {
    let mut m = BTreeMap::new();
    m.insert(10, (1, 2));
    m.insert(20, (3, 4));
    m.insert(30, (5, 6));
    m
}

fn changed_and_counted() {
    let mut m = b();
    for (i, (k, v)) in m.iter_mut().enumerate() {
        v.push(i as u32 + 100);
        println!("{} {:?}", k, v);
    }
    println!("{:?}", m);
}

struct S {
    m: BTreeMap<u32, (u32, u32)>,
    name: String,
}
impl S {
    fn show(&self) {
        for (i, (k, (a, b))) in self.m.iter().enumerate() {
            println!("{} {} {} {} {}", self.name, i, k, a, b);
        }
    }
    fn grow(&mut self) {
        for (i, (_, v)) in self.m.iter_mut().enumerate() {
            v.0 += i as u32;
        }
    }
}
fn of_a_field() {
    let mut s = S {
        m: n(),
        name: "s".to_string(),
    };
    s.grow();
    s.show();
}

fn maps_in_a_map() {
    let mut mm: BTreeMap<u32, BTreeMap<String, Vec<u32>>> = BTreeMap::new();
    mm.insert(1, b());
    mm.insert(2, b());
    for (i, (k, inner)) in mm.iter().enumerate() {
        for (j, (name, v)) in inner.iter().enumerate() {
            println!("{} {} {} {} {:?}", i, k, j, name, v);
        }
    }
    for kv in &mm {
        println!("{} {}", kv.0, kv.1.len());
        for e in kv.1 {
            println!("{:?}", e);
        }
    }
}

fn left_early() {
    let m = n();
    for (i, (k, v)) in m.iter().enumerate() {
        if i == 1 {
            continue;
        }
        if *k > 25 {
            break;
        }
        println!("{} {} {:?}", i, k, v);
    }
    let v = vec![5, 6];
    for (i, x) in v.iter().enumerate() {
        println!("{} {}", i, x);
    }
    for (i, (a, b)) in vec![(1, 2)].iter().enumerate() {
        println!("{} {} {}", i, a, b);
    }
}

fn beside_a_list() {
    let m = n();
    for ((k, v), x) in m.iter().zip(vec![7, 8, 9]) {
        println!("{} {:?} {}", k, v, x);
    }
    for (i, ((k, _), x)) in m.iter().zip(vec![7, 8, 9]).enumerate() {
        println!("{} {} {}", i, k, x);
    }
}

fn some_of_them() {
    let m = n();
    for (i, (k, v)) in m.iter().enumerate().skip(1) {
        println!("{} {} {:?}", i, k, v);
    }
    for (i, (k, v)) in m.iter().skip(1).enumerate() {
        println!("{} {} {:?}", i, k, v);
    }
    for (i, (k, v)) in m.iter().enumerate().take(2) {
        println!("{} {} {:?}", i, k, v);
    }
    for (i, (k, v)) in m.iter().take(2).enumerate() {
        println!("{} {} {:?}", i, k, v);
    }
    for (k, v) in m.iter().skip(1) {
        println!("{} {:?}", k, v);
    }
    for kv in m.iter().take(1) {
        println!("{:?}", kv);
    }
}

fn from_the_end() {
    let m = n();
    for (i, (k, v)) in m.iter().rev().enumerate() {
        println!("{} {} {:?}", i, k, v);
    }
    for (i, (k, v)) in m.iter().enumerate().rev() {
        println!("{} {} {:?}", i, k, v);
    }
    for (k, v) in m.iter().rev() {
        println!("{} {:?}", k, v);
    }
    for (k, v) in m.into_iter().rev() {
        println!("{} {:?}", k, v);
    }
}

fn looked_ahead() {
    let m = n();
    let mut it = m.iter().peekable();
    while let Some((k, v)) = it.next() {
        println!("{} {:?} {}", k, v, it.peek().is_some());
        if let Some((nk, _)) = it.peek() {
            println!("next {}", nk);
        }
    }
    let mut e = m.iter().enumerate();
    while let Some((i, (k, v))) = e.next() {
        println!("{} {} {:?}", i, k, v);
    }
}

fn keys_and_values() {
    let mut m = b();
    for (i, v) in m.values_mut().enumerate() {
        v.push(i as u32);
    }
    for v in m.values_mut() {
        v.push(7);
    }
    println!("{:?}", m);
    for (i, v) in m.values().enumerate() {
        println!("{} {:?}", i, v);
    }
    for (i, k) in m.keys().enumerate() {
        println!("{} {}", i, k);
    }
    for (i, k) in m.into_keys().enumerate() {
        println!("{} {}", i, k);
    }
}

fn without_an_order() {
    let mut h: HashMap<String, i32> = HashMap::new();
    h.insert("x".into(), 1);
    for (i, (k, v)) in h.iter().enumerate() {
        println!("{} {} {}", i, k, v);
    }
    for (i, (_, v)) in h.iter_mut().enumerate() {
        *v += i as i32 + 5;
    }
    for kv in &h {
        println!("{:?}", kv);
    }
    for (i, e) in h.iter().enumerate() {
        println!("{} {:?}", i, e);
    }
    for (i, (k, v)) in h.drain().enumerate() {
        println!("{} {} {}", i, k, v);
    }
    println!("{}", h.len());
}

fn in_a_list() {
    let v: Vec<BTreeMap<u32, (u32, u32)>> = vec![n(), n()];
    for (i, m) in v.iter().enumerate() {
        for (j, (k, _)) in m.iter().enumerate() {
            println!("{} {} {}", i, j, k);
        }
    }
    for (j, (k, _)) in v[1].iter().enumerate() {
        println!("{} {}", j, k);
    }
    if let Some(m) = v.get(0) {
        for (j, (k, (a, _))) in m.iter().enumerate() {
            println!("{} {} {}", j, k, a);
        }
    }
    for (j, (k, _)) in v.first().unwrap().iter().enumerate() {
        println!("{} {}", j, k);
    }
}

fn show<K: std::fmt::Debug, V: std::fmt::Debug>(m: &BTreeMap<K, V>) {
    for (i, (k, v)) in m.iter().enumerate() {
        println!("{} {:?} {:?}", i, k, v);
    }
    for e in m {
        println!("{:?}", e);
    }
}
fn of_any_type() {
    show(&n());
    show(&b());
}

fn names_left_out() {
    let m = n();
    for (i, _) in m.iter().enumerate() {
        print!("{} ", i);
    }
    for (_, kv) in m.iter().enumerate() {
        print!("{:?} ", kv);
    }
    for _ in m.iter().enumerate() {
        print!(".");
    }
    for _ in &m {
        print!("-");
    }
    for (_, _) in &m {
        print!("+");
    }
    for (_, (_, v)) in m.iter().enumerate() {
        print!("{} ", v.0);
    }
    println!();
}

type Index = BTreeMap<u32, (u32, u32)>;
fn get() -> Index {
    n()
}
fn given_by_a_function() {
    for (i, (k, v)) in get().iter().enumerate() {
        println!("{} {} {:?}", i, k, v);
    }
    for (i, (k, v)) in get().into_iter().enumerate() {
        println!("{} {} {:?}", i, k, v);
    }
    let x = get();
    for (i, (k, v)) in x.clone().iter().enumerate() {
        println!("{} {} {:?}", i, k, v);
    }
}

fn without_a_loop() {
    let m = n();
    let total: u32 = m
        .iter()
        .enumerate()
        .map(|(i, (k, v))| i as u32 * k + v.0)
        .sum();
    println!("{}", total);
    m.iter()
        .enumerate()
        .for_each(|(i, (k, v))| println!("{} {} {:?}", i, k, v));
    m.iter().for_each(|(k, v)| println!("{} {:?}", k, v));
    m.iter().for_each(|kv| println!("{:?}", kv));
    let mut m = m;
    m.iter_mut().for_each(|(k, v)| v.0 += k);
    m.iter_mut()
        .enumerate()
        .for_each(|(i, (_, v))| v.1 += i as u32);
    println!("{:?}", m);
}

fn other_things_are_counted_as_before() {
    let h: BinaryHeap<(u32, u32)> = vec![(1, 2), (3, 4)].into_iter().collect();
    for (i, (a, b)) in h.into_sorted_vec().iter().enumerate() {
        println!("{} {} {}", i, a, b);
    }
    let m = n();
    for (i, c) in "abc".chars().enumerate() {
        println!("{} {}", i, c);
    }
    for (i, l) in "x\ny".lines().enumerate() {
        println!("{} {}", i, l);
    }
    for (i, n) in (5..8).enumerate() {
        println!("{} {}", i, n);
    }
    println!("{:?}", m);
}

fn taken_apart() {
    let m = n();
    for (k, &(a, b)) in &m {
        println!("{} {} {}", k, a, b);
    }
    for (i, (&k, &(a, b))) in m.iter().enumerate() {
        println!("{} {} {} {}", i, k, a, b);
    }
    for (&k, v) in m.iter() {
        println!("{} {:?}", k, v);
    }
    for (i, &x) in [4, 5].iter().enumerate() {
        println!("{} {}", i, x);
    }
}

fn a_part_of_it() {
    let m = n();
    for (i, (k, v)) in m.range(15..).enumerate() {
        println!("{} {} {:?}", i, k, v);
    }
    for (i, (k, v)) in m.iter().filter(|(_, v)| v.0 > 1).enumerate() {
        println!("{} {} {:?}", i, k, v);
    }
    for (i, k) in m.iter().map(|(k, _)| k).enumerate() {
        println!("{} {}", i, k);
    }
    let first = m.iter().next();
    println!("{:?} {:?}", first, m.iter().last());
    println!("{:?}", m.iter().enumerate().last());
}

fn names_of_the_program() {
    let mut i = 0;
    let m = n();
    for (n, (k, v)) in m.iter().enumerate() {
        i += n;
        let f = |x: u32| x + k + n as u32;
        println!("{} {}", f(v.0), i);
    }
    for (i, mut e) in vec![1, 2].into_iter().enumerate() {
        e += 1;
        println!("{} {}", i, e);
    }
    for (mut i, (k, _)) in m.iter().enumerate() {
        i += 10;
        println!("{} {}", i, k);
    }
}

enum E {
    M(BTreeMap<u32, (u32, u32)>),
    V(Vec<u32>),
}
fn in_a_variant() {
    for e in [E::M(n()), E::V(vec![4, 5])] {
        match &e {
            E::M(m) => {
                for (i, (k, v)) in m.iter().enumerate() {
                    println!("{} {} {:?}", i, k, v);
                }
            }
            E::V(v) => {
                for (i, x) in v.iter().enumerate() {
                    println!("{} {}", i, x);
                }
            }
        }
    }
}

fn main() {
    changed_and_counted();
    of_a_field();
    maps_in_a_map();
    left_early();
    beside_a_list();
    some_of_them();
    from_the_end();
    looked_ahead();
    keys_and_values();
    without_an_order();
    in_a_list();
    of_any_type();
    names_left_out();
    given_by_a_function();
    without_a_loop();
    other_things_are_counted_as_before();
    taken_apart();
    a_part_of_it();
    names_of_the_program();
    in_a_variant();
}
