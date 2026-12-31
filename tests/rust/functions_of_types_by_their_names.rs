use std::collections::BTreeMap;
use std::str::FromStr;
#[derive(Debug, PartialEq, Clone, Copy)]
enum Op {
    Add,
    Sub,
}
impl FromStr for Op {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "+" => Ok(Op::Add),
            "-" => Ok(Op::Sub),
            o => Err(format!("bad {o}")),
        }
    }
}
fn len_all(xs: &[String]) -> usize {
    xs.iter().map(String::len).sum()
}
fn main() {
    let words = vec!["b".to_string(), "aa".to_string()];
    println!("{}", len_all(&words));
    println!(
        "{:?}",
        words
            .iter()
            .map(String::as_str)
            .map(str::to_uppercase)
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        ["+", "-", "x"]
            .iter()
            .map(|s| Op::from_str(s))
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        ["+", "-"]
            .iter()
            .map(|s| s.parse::<Op>())
            .collect::<Result<Vec<_>, _>>()
    );
    println!(
        "{:?}",
        vec![Some(1), None, Some(3)]
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect::<Vec<i32>>()
    );
    println!(
        "{:?}",
        vec![vec![1, 2], vec![3]]
            .iter()
            .map(Vec::len)
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        [1.5f64, -2.0]
            .iter()
            .copied()
            .map(f64::abs)
            .fold(f64::MIN, f64::max)
    );
    println!(
        "{:?}",
        [3i32, -4].iter().copied().map(i32::abs).max_by(Ord::cmp)
    );
    println!(
        "{:?}",
        "a b"
            .split(' ')
            .map(ToString::to_string)
            .map(Some)
            .collect::<Vec<_>>()
    );
    let m: BTreeMap<String, usize> = words
        .iter()
        .cloned()
        .map(|w| {
            let n = w.len();
            (w, n)
        })
        .collect();
    println!("{:?} {:?}", m, Iterator::min(m.values()));
    println!(
        "{:?}",
        words.iter().map(AsRef::as_ref).collect::<Vec<&str>>()
    );
    println!("{}", PartialOrd::ge(&2, &1) && !PartialEq::ne(&1, &1));
}
