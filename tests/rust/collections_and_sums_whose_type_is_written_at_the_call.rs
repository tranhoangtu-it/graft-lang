use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::convert::TryInto;
fn main() {
    let list = ["80", "443", "99999", "-1", "x", "8080", "300"];
    println!("{}", list.iter().map(|s| s.parse().unwrap_or(0)).sum::<u32>());
    println!("{}", list.iter().map(|s| s.parse().unwrap_or(1)).sum::<i32>());
    println!("{}", list.iter().take(2).map(|s| s.parse().unwrap_or(1)).product::<u64>());
    println!("{:?}", list.iter().map(|s| s.parse().unwrap_or(1)).collect::<Vec<u8>>());
    println!("{:?}", list.iter().map(|s| s.parse().unwrap_or(1)).filter(|n| *n > 1).collect::<Vec<i8>>());
    println!("{:?}", list.iter().map(|s| s.parse().unwrap_or(1)).collect::<HashSet<u8>>().len());
    println!("{:?}", list.iter().map(|s| s.parse().unwrap_or(1)).collect::<BTreeSet<u16>>());
    println!("{:?}", list.iter().map(|s| s.parse().unwrap_or(1)).collect::<VecDeque<u16>>());
    println!("{:?}", list.iter().map(|s| (*s, s.parse().unwrap_or(1))).collect::<BTreeMap<&str, u16>>());
    println!("{:?}", list.iter().map(|s| (s.to_string(), s.parse().unwrap_or(1))).collect::<HashMap<String, u8>>().len());
    println!("{:?}", list.iter().filter_map(|s| s.parse().ok()).collect::<Vec<u8>>());
    println!("{:?}", list.iter().map(|s| s.parse()).collect::<Result<Vec<u8>, _>>());
    println!("{:?}", list.iter().take(1).map(|s| s.parse()).collect::<Result<Vec<u8>, _>>());
    println!("{:?}", list.iter().map(|s| s.parse().ok()).collect::<Option<Vec<u8>>>());
    println!("{:?}", list.iter().map(|s| s.parse().map_err(|_| s.to_string())).collect::<Result<Vec<u16>, String>>());
    println!("{:?}", [1i64, 300, -5].iter().map(|n| (*n).try_into().unwrap_or(9)).collect::<Vec<u8>>());
    println!("{}", [1i64, 300, -5].iter().map(|&n| n.try_into().unwrap_or(9)).sum::<u32>());
    let big = list.iter().map(|s| s.parse().unwrap_or(0)).max().unwrap_or(0);
    println!("{big}");
    let t: f32 = list.iter().map(|s| s.parse().unwrap_or(0.5)).sum();
    println!("{t}");
    println!("{}", ["0.1", "0.2", "x"].iter().map(|s| s.parse().unwrap_or(0.5)).sum::<f32>());
}
