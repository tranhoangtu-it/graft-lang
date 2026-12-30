// `&a
//  &b` and the other operators between two sets, and what sets have beside `insert`.
use std::collections::BTreeSet;
use std::collections::HashSet;
use std::ops::Bound::*;

fn case_set_ops_btree() {
    let a = BTreeSet::from([1, 2, 3]);
    let b = BTreeSet::from([2, 3, 4]);
    println!("{:?} {:?} {:?} {:?}", &a | &b, &a & &b, &a - &b, &a ^ &b);
}

fn case_set_ops_hash() {
    let a = HashSet::from([1, 2, 3]);
    let b = HashSet::from([2, 3, 4]);
    let mut u: Vec<i32> = (&a | &b).into_iter().collect();
    u.sort();
    println!("{:?}", u);
    println!("{}", (&a & &b).len());
    println!("{:?}", &a - &b);
    println!("{}", (&a ^ &b).len());
}

fn case_set_ops_var() {
    let a: BTreeSet<char> = "hello".chars().collect();
    let b: BTreeSet<char> = "world".chars().collect();
    let c: BTreeSet<char> = &a & &b;
    println!("{:?}", c);
    let d = &(&a | &b) - &c;
    println!("{:?}", d);
    println!("{:?} {:?}", a, b);
}

fn case_set_ops_strings() {
    let a: BTreeSet<String> = ["x", "y"].iter().map(|s| s.to_string()).collect();
    let b: BTreeSet<String> = ["y"].iter().map(|s| s.to_string()).collect();
    println!("{:?}", &a - &b);
    println!("{:?}", &b | &a);
}

fn both(a: &HashSet<i32>, b: &HashSet<i32>) -> HashSet<i32> {
    a & b
}
fn case_set_ops_params() {
    println!("{:?}", both(&HashSet::from([1, 2]), &HashSet::from([2, 3])));
}

fn case_set_ops_empty() {
    let a: BTreeSet<i32> = BTreeSet::new();
    let b = BTreeSet::from([1]);
    println!("{:?} {:?} {:?} {:?}", &a | &b, &a & &b, &a - &b, &a ^ &b);
}

fn case_set_drain() {
    let mut a = HashSet::from([1, 2, 3]);
    let mut v: Vec<i32> = a.drain().collect();
    v.sort();
    println!("{:?} {:?}", v, a);
    for x in a.drain() {
        println!("{}", x);
    }
}

fn case_set_replace() {
    let mut a = HashSet::from([1]);
    println!("{:?} {:?} {:?}", a.replace(1), a.replace(2), a.len());
    let mut b = BTreeSet::from(["a".to_string()]);
    println!(
        "{:?} {:?} {:?}",
        b.replace("a".into()),
        b.replace("b".into()),
        b
    );
}

fn case_set_take() {
    let mut a = HashSet::from([1]);
    println!("{:?} {:?} {:?}", a.take(&1), a.take(&2), a);
    a.insert(3);
    println!("{:?} {:?}", a.get(&3), a.get(&4));
}

fn case_set_relations() {
    let a = HashSet::from([1, 2]);
    let b = HashSet::from([1, 2, 3]);
    println!(
        "{} {} {} {}",
        a.is_subset(&b),
        b.is_superset(&a),
        a.is_disjoint(&b),
        a.is_superset(&b)
    );
    let c = BTreeSet::from([1]);
    let d = BTreeSet::from([2]);
    println!(
        "{} {} {}",
        c.is_disjoint(&d),
        c.is_subset(&d),
        c.is_superset(&c)
    );
}

fn case_set_split_off() {
    let mut a = BTreeSet::from([1, 2, 3, 4]);
    let b = a.split_off(&3);
    println!("{:?} {:?}", a, b);
}

fn case_set_range() {
    let a: BTreeSet<i32> = (1..10).collect();
    println!("{:?}", a.range(3..5).collect::<Vec<_>>());
    println!("{:?} {:?}", a.range(..5).next_back(), a.range(5..).next());
    for x in a.range(7..=8) {
        println!("{}", x);
    }
    println!("{:?}", a.range(4..).nth(1));
}

fn case_set_range_bounds() {
    let a: BTreeSet<i32> = (1..10).collect();
    println!("{:?}", a.range((Excluded(3), Unbounded)).next());
    println!(
        "{:?}",
        a.range((Included(3), Excluded(6)))
            .copied()
            .collect::<Vec<i32>>()
    );
}

fn case_set_append() {
    let mut a = BTreeSet::from([1, 2]);
    let mut b = BTreeSet::from([2, 3]);
    a.append(&mut b);
    println!("{:?} {:?}", a, b);
    a.extend([7, 5]);
    a.extend(vec![0]);
    println!("{:?}", a);
    a.extend(&BTreeSet::from([100]));
    println!("{:?}", a);
}

fn case_set_retain() {
    let mut a: BTreeSet<i32> = (0..10).collect();
    a.retain(|x| x % 3 == 0);
    println!("{:?}", a);
    let mut h: HashSet<i32> = (0..10).collect();
    h.retain(|&x| x > 8);
    println!("{:?}", h);
}

fn case_set_iter_ops() {
    let a = BTreeSet::from([1, 2, 3]);
    let b = BTreeSet::from([2, 3, 4]);
    for x in a.intersection(&b) {
        println!("{}", x);
    }
    let u: Vec<_> = a.union(&b).cloned().collect();
    println!("{:?}", u);
    println!("{:?}", a.symmetric_difference(&b).collect::<Vec<_>>());
    println!("{}", a.difference(&b).count());
    println!("{:?}", a.iter().rev().next());
}

fn case_set_insert_result() {
    let mut seen = HashSet::new();
    let d: Vec<i32> = [1, 2, 1, 3, 2]
        .into_iter()
        .filter(|x| !seen.insert(*x))
        .collect();
    println!("{:?}", d);
    println!("{} {}", seen.remove(&1), seen.remove(&9));
}

fn case_set_eq() {
    println!("{}", HashSet::from([1, 2]) == HashSet::from([2, 1]));
    println!("{:?}", BTreeSet::from([1, 2]).cmp(&BTreeSet::from([1, 3])));
    let s: HashSet<char> = "abc".chars().collect();
    println!("{}", s.contains(&'b'));
}

fn case_set_iter_index() {
    let a = BTreeSet::from([10, 20, 30]);
    println!(
        "{:?} {:?}",
        a.iter().nth(1),
        a.iter().position(|x| *x == 30)
    );
    let m: i32 = a.iter().sum();
    println!("{} {:?} {:?}", m, a.iter().max(), a.iter().min());
}

fn case_set_ops_multi() {
    let sets = vec![
        BTreeSet::from([1, 2, 3]),
        BTreeSet::from([2, 3]),
        BTreeSet::from([3, 9]),
    ];
    let all = sets.iter().skip(1).fold(sets[0].clone(), |acc, s| &acc & s);
    println!("{:?}", all);
    let u = sets.iter().fold(BTreeSet::new(), |acc, s| &acc | s);
    println!("{:?}", u);
}

fn case_set_assign_ops() {
    let mut a = BTreeSet::from([1, 2, 3]);
    let b = BTreeSet::from([2]);
    a = &a - &b;
    println!("{:?}", a);
}

fn main() {
    case_set_ops_btree();
    case_set_ops_hash();
    case_set_ops_var();
    case_set_ops_strings();
    case_set_ops_params();
    case_set_ops_empty();
    case_set_drain();
    case_set_replace();
    case_set_take();
    case_set_relations();
    case_set_split_off();
    case_set_range();
    case_set_range_bounds();
    case_set_append();
    case_set_retain();
    case_set_iter_ops();
    case_set_insert_result();
    case_set_eq();
    case_set_iter_index();
    case_set_ops_multi();
    case_set_assign_ops();
}
