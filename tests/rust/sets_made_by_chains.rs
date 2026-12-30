use std::collections::*;

fn main() {
    let mut b: BTreeSet<i32> = [3, 1, 2].iter().map(|s| s * 2).collect();
    let mut h = vec![1, 2, 3].into_iter().collect::<HashSet<i32>>();
    let two = &2;
    println!("{:?} {:?}", b.take(two), b.take(two));
    println!("{:?} {:?}", h.take(two), h.take(two));
    let sets = vec![BTreeSet::from([5, 6]), BTreeSet::from([7])];
    let mut s = sets.clone().into_iter().next().unwrap();
    let six = 6;
    println!("{:?} {:?}", s.take(&six), s.len());
    for x in [5, 7].iter() {
        println!("{:?}", s.take(x));
    }
    let mut sets = sets;
    println!("{:?}", sets.iter_mut().next().unwrap().take(&5));
    println!("{:?}", sets.last_mut().unwrap().take(&7));
    println!("{:?}", sets);
    let it = b.iter();
    let n = 1;
    println!("{:?}", it.take(n).collect::<Vec<_>>());
    let it = h.iter().copied();
    println!("{:?}", it.take(n).count());
    let some = Some(BTreeSet::from([1, 2, 3]));
    println!(
        "{:?}",
        some.as_ref()
            .unwrap()
            .iter()
            .take(n + 1)
            .collect::<Vec<_>>()
    );
    let words: BTreeSet<&str> = "a b c".split(' ').collect();
    println!(
        "{:?} {:?}",
        words.iter().take(n).collect::<Vec<_>>(),
        words.get("b")
    );
    println!(
        "{:?} {:?}",
        some.as_ref()
            .unwrap()
            .iter()
            .copied()
            .take(n)
            .collect::<Vec<_>>(),
        some.as_ref().unwrap().iter().cloned().next()
    );
    let list = vec![4, 5, 6];
    let first = list.iter().copied().next();
    println!(
        "{:?} {:?} {:?}",
        first,
        list.iter().cloned().next(),
        list.iter().copied().next_back()
    );
    let mut it = list.iter().copied();
    println!(
        "{:?} {:?} {:?} {:?}",
        it.next(),
        it.next(),
        it.next(),
        it.next()
    );
    let mut it = list.iter().cloned();
    while let Some(x) = it.next() {
        print!("{} ", x);
    }
    println!("{:?}", list);
}
