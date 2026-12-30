use std::collections::{BTreeMap, HashMap, HashSet, BTreeSet};
macro_rules! hashmap {
    () => { HashMap::new() };
    ($($key:expr => $value:expr),+ $(,)?) => {{
        let mut m = HashMap::new();
        $( m.insert($key, $value); )+
        m
    }};
}
macro_rules! btree { ($($k:expr => $v:expr),* $(,)?) => { BTreeMap::from([$(($k, $v)),*]) }; }
macro_rules! set { ($($x:expr),* $(,)?) => {{ let mut s = HashSet::new(); $(s.insert($x);)* s }}; }
macro_rules! bset { ($($x:expr),*) => { [$($x),*].into_iter().collect::<BTreeSet<_>>() }; }
macro_rules! my_vec {
    () => { Vec::new() };
    ($elem:expr; $n:expr) => { vec![$elem; $n] };
    ($($x:expr),+ $(,)?) => { { let mut v = Vec::new(); $(v.push($x);)+ v } };
}
macro_rules! strings { ($($s:expr),*) => { vec![$($s.to_string()),*] }; }
fn main() {
    let m = hashmap! { "one" => 1, "two" => 2, "three" => 3, };
    let mut ks: Vec<_> = m.iter().map(|(k, v)| format!("{k}={v}")).collect(); ks.sort();
    println!("{}", ks.join(","));
    let e: HashMap<String, i32> = hashmap!();
    println!("{}", e.len());
    let b = btree! { 3 => "c", 1 => "a" };
    println!("{:?}", b);
    let s = set![1, 2, 2, 3];
    println!("{} {}", s.len(), s.contains(&2));
    println!("{:?}", bset![3, 1, 2, 1]);
    let v: Vec<i32> = my_vec![];
    println!("{:?} {:?} {:?}", v, my_vec![7; 3], my_vec![1, 2, 3,]);
    let ss = strings!["a", 'b', 3];
    println!("{:?}", ss);
    let nested = hashmap! { "x" => my_vec![1, 2], "y" => my_vec![3] };
    println!("{}", nested["x"].len() + nested["y"].len());
}
