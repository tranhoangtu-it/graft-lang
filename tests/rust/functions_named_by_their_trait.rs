use std::collections::HashMap;
#[derive(Debug, Clone, Default, PartialEq)]
struct Item {
    name: String,
    n: i32,
}
impl From<&str> for Item {
    fn from(s: &str) -> Self {
        Item {
            name: s.to_string(),
            n: 1,
        }
    }
}
fn main() {
    let v: Vec<Item> = ["a", "b"].iter().copied().map(Item::from).collect();
    println!("{:?}", v);
    let w: Vec<String> = ["a", "b"].iter().map(ToString::to_string).collect();
    println!("{:?}", w);
    let w: Vec<String> = ["a", "b"].iter().map(|s| ToOwned::to_owned(*s)).collect();
    println!("{:?}", w);
    let w: Vec<String> = ["a", "b"].into_iter().map(ToOwned::to_owned).collect();
    println!("{:?}", w);
    let c: Vec<Item> = v.iter().map(Clone::clone).collect();
    println!("{}", c == v);
    let fs = [2.5, -1.0, 9.25];
    println!("{:?}", fs.iter().copied().max_by(f64::total_cmp));
    println!("{:?}", fs.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
    let d: Item = Default::default();
    println!("{:?}", d);
    println!("{:?}", std::ops::Add::add(1, 2));
    println!("{:?}", Ord::cmp(&1, &2));
    println!("{:?}", Iterator::sum::<i32>([1, 2, 3].iter()));
    println!(
        "{}",
        Iterator::map([1, 2, 3].iter(), |x| x * 2).max().unwrap()
    );
    let i: Item = Into::into("q");
    println!("{:?} {}", i, ToString::to_string(&5));
    let mut m: HashMap<String, Item> = HashMap::new();
    m.entry("k".to_string()).or_insert_with(Default::default).n += 2;
    println!("{:?}", m["k"]);
    let mut v = vec![3, 1, 2];
    v.sort_by(Ord::cmp);
    println!("{:?} {}", v, PartialOrd::lt(&1, &2));
    v.sort_by(|a, b| Ord::cmp(b, a));
    println!("{:?} {}", v, PartialEq::eq(&1, &1));
    println!("{}", Clone::clone(&v).len());
    println!("{}", Iterator::count("abc".chars()));
}
