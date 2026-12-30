// What is in a list that may be there: `map.get(key).into_iter().flatten()`.
use std::collections::*;
fn main() {
    let mut m: HashMap<&str, Vec<i32>> = HashMap::new();
    m.insert("a", vec![1, 2]);
    for x in m.get("a").into_iter().flatten() { print!("{x} ");
    } for x in m.get("b").into_iter().flatten() { print!("{x} ");
    } println!("{}", m.get("a").into_iter().flatten().sum::<i32>());
    let o: Option<Vec<String>> = Some(vec!["q".into()]);
    println!("{:?}", o.iter().flatten().collect::<Vec<_>>());
    println!("{:?}", o.into_iter().flatten().map(|s| s + "!").collect::<Vec<_>>());
    let oo: Option<Option<i32>> = Some(Some(3));
    println!("{:?}", oo.flatten());
    let s: Option<BTreeSet<i32>> = Some([3, 1].into());
    for x in s.iter().flatten() { print!("{x} ");
    } println!("{}", s.iter().flatten().count());
    let v = vec![Some(1), None, Some(3)];
    println!("{:?}", v.iter().flatten().collect::<Vec<_>>());
    for w in [Some(vec![1]), None].iter().flatten() { println!("{w:?}");
    } }
