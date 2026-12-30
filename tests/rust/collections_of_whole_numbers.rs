use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};

fn main() {
    // names that lists have too, on sets of numbers
    let s: BTreeSet<usize> = [0, 1, 2, 5].into();
    println!("{:?} {:?} {:?}", s.get(&5), s.get(&3), s.get(&0));
    println!("{:?} {:?}", s.iter().position(|x| *x == 5), s.contains(&3));
    println!("{:?} {:?}", s.iter().min(), s.iter().max());
    println!("{:?}", s.iter().skip(2).collect::<Vec<_>>());
    println!("{:?}", s.iter().rev().take(2).collect::<Vec<_>>());
    println!("{:?}", s.iter().step_by(2).collect::<Vec<_>>());
    println!(
        "{:?}",
        s.iter()
            .zip(s.iter().skip(1))
            .map(|(a, b)| b - a)
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        s.iter().fold(String::new(), |a, x| a + &x.to_string())
    );
    println!("{:?}", s.iter().partition::<Vec<usize>, _>(|x| **x > 1));
    println!(
        "{:?} {:?}",
        s.iter().find(|x| **x > 1),
        s.iter().any(|x| *x == 2)
    );
    println!("{:?}", s.iter().map(|x| x * 2).collect::<BTreeSet<_>>());
    println!("{:?}", s.iter().min_by_key(|x| (**x as i32 - 2).abs()));
    println!("{:?} {:?}", s.len(), s.is_empty());
    println!(
        "{:?}",
        s.iter().enumerate().map(|(i, x)| i * x).sum::<usize>()
    );
    println!(
        "{:?} {:?}",
        s.first().copied(),
        s.last().cloned().unwrap_or(9)
    );
    println!("{:?}", s.range(1..=2).count());
    println!("{:?}", s.range(..=1).rev().collect::<Vec<_>>());
    println!("{:?} {:?}", s.range(3..).next(), s.range(6..).next());
    println!("{:?}", s == BTreeSet::from([5, 2, 1, 0]));
    println!("{:?}", s < BTreeSet::from([0, 1, 3]));
    println!(
        "{:?}",
        s.difference(&BTreeSet::from([1]))
            .copied()
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        s.symmetric_difference(&BTreeSet::from([1, 9]))
            .collect::<Vec<_>>()
    );
    let mut t = s.clone();
    t.extend(&[7, 8]);
    t.extend(s.iter().map(|x| x + 10));
    println!("{:?}", t);
    println!("{:?}", t.insert(7));
    let removed: Vec<bool> = [7, 7, 0].iter().map(|x| t.remove(x)).collect();
    println!("{:?}", removed);
    let h: HashSet<usize> = [3].into();
    println!("{:?} {:?} {:?}", h.get(&3), h.get(&0), h.iter().next());
    println!("{:?} {:?}", h.iter().copied().max(), h.contains(&0));
    // maps with whole numbers as keys
    let m: BTreeMap<usize, &str> = [(0, "z"), (1, "o"), (7, "s")].into();
    println!("{:?} {:?} {:?}", m.get(&7), m.get(&2), m.get(&0));
    println!("{:?} {:?}", m.iter().nth(2), m.iter().nth(7));
    println!("{:?} {:?}", m.values().nth(1), m.keys().nth(2));
    println!("{:?} {:?}", m.iter().next(), m.iter().last());
    println!(
        "{:?}",
        m.iter()
            .skip(1)
            .map(|(k, v)| format!("{k}{v}"))
            .collect::<Vec<_>>()
    );
    println!(
        "{:?} {:?}",
        m.iter().position(|(k, _)| *k == 7),
        m.values().position(|v| *v == "o")
    );
    println!("{:?}", m.iter().find(|(k, _)| **k > 0));
    println!("{:?} {:?}", m.keys().max(), m.values().min());
    println!("{:?}", m.iter().rev().next());
    println!("{:?}", m.iter().max_by_key(|(k, _)| **k));
    println!("{:?}", m.into_iter().map(|(k, _)| k).sum::<usize>());
    let mut hm: HashMap<i32, i32> = HashMap::new();
    println!(
        "{:?} {:?} {:?}",
        hm.insert(1, 10),
        hm.insert(1, 11),
        hm.insert(0, 5)
    );
    println!("{:?} {:?}", hm.get(&1), hm.get(&0));
    println!("{:?} {:?} {:?}", hm.remove(&1), hm.remove(&1), hm.len());
    println!(
        "{:?} {:?}",
        hm.get(&0).copied().unwrap_or(-1),
        hm.get(&9).copied().unwrap_or(-1)
    );
    // deques and heaps
    let mut d: VecDeque<usize> = [4, 5, 6].into();
    println!("{:?} {:?}", d.get(1), d.get(3));
    println!("{:?}", d.remove(1));
    println!(
        "{:?} {:?} {:?}",
        d.iter().nth(1),
        d.contains(&5),
        d.iter().rev().next()
    );
    d.insert(1, 9);
    d.push_front(1);
    println!(
        "{:?} {:?} {:?}",
        d,
        d[1],
        d.iter().skip(1).take(2).collect::<Vec<_>>()
    );
    println!("{:?} {:?}", d.iter().max(), d.iter().min_by_key(|x| **x));
    println!(
        "{:?}",
        d.iter()
            .copied()
            .filter(|x| x % 2 == 1)
            .collect::<VecDeque<_>>()
    );
    d.extend([2, 2]);
    println!("{:?} {:?}", d.len(), d.into_iter().collect::<Vec<_>>());
    let mut b: BinaryHeap<usize> = [1, 8, 3].into();
    println!("{:?}", b.pop());
    println!("{:?}", b.peek());
    b.push(2);
    b.extend([9, 0]);
    println!("{:?} {:?}", b.len(), b.into_sorted_vec());
}
