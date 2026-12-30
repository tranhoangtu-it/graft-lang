// `collect::<Vec<u8>>()` says of what kind the numbers are, if nothing else does.
use std::collections::{BTreeMap, BTreeSet, HashSet};

fn main() {
    let v = [1, 2];
    let w = v.iter().copied().collect::<Vec<u8>>();
    println!("{} {}", !w[0], !v[0]);

    let y = [3, 4].iter().map(|x| x * 2).collect::<Vec<u16>>();
    println!("{:?} {}", y, !y[0]);
    let odd = (1..6).filter_map(|x| if x % 2 == 1 { Some(x * 50) } else { None }).collect::<Vec<u8>>();
    println!("{:?} {}", odd, odd[2].wrapping_add(odd[0]));

    let bytes = (0..3).collect::<Vec<u8>>();
    println!("{:?}", bytes.iter().map(|x| !x).collect::<Vec<_>>());
    let down = (0..4).rev().step_by(2).collect::<Vec<i8>>();
    println!("{:?}", down.iter().map(|x| !x).collect::<Vec<_>>());

    let set = [5, 5, 6].into_iter().collect::<BTreeSet<u16>>();
    println!("{:?} {:?}", set, set.iter().map(|x| !x).collect::<Vec<_>>());
    let few = (0..3).map(|i| i * 2).collect::<HashSet<u8>>();
    println!("{:?}", few.iter().map(|x| !x).max());
    let by_name = [("a", 1), ("b", 2)].into_iter().collect::<BTreeMap<&str, u8>>();
    println!("{}", !by_name["a"]);

    // What says nothing about a kind stays as it is.
    let words = "b a b".split(' ').collect::<BTreeSet<_>>();
    println!("{:?}", words.iter().collect::<Vec<_>>());
    let pairs = by_name.iter().collect::<Vec<(&&str, &u8)>>();
    println!("{:?}", pairs);
}
