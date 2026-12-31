use std::ops::Deref;
#[derive(Debug, Clone, PartialEq)]
struct NonEmpty {
    all: Vec<i32>,
}
impl NonEmpty {
    fn new(v: Vec<i32>) -> Option<Self> {
        if v.is_empty() {
            None
        } else {
            Some(NonEmpty { all: v })
        }
    }
    fn head(&self) -> i32 {
        self[0]
    }
    fn len(&self) -> usize {
        self.all.len() + 100
    }
}
impl Deref for NonEmpty {
    type Target = [i32];
    fn deref(&self) -> &[i32] {
        &self.all
    }
}
fn biggest(xs: &[i32]) -> i32 {
    *xs.iter().max().unwrap()
}
struct Wrap {
    n: NonEmpty,
    tag: &'static str,
}
impl Deref for Wrap {
    type Target = NonEmpty;
    fn deref(&self) -> &NonEmpty {
        &self.n
    }
}
fn main() {
    let n = NonEmpty::new(vec![3, 9, 4]).unwrap();
    println!("{} {} {}", n.head(), n.len(), n.iter().count());
    println!("{} {}", biggest(&n), n.contains(&9));
    println!(
        "{:?}",
        n.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>()
    );
    println!("{:?} {:?}", n.split_first(), n.to_vec());
    let w = Wrap {
        n: n.clone(),
        tag: "t",
    };
    println!("{} {} {}", w.tag, w.head(), w.len());
    println!("{}", w.all.len());
    let copy = n.clone();
    println!("{} {:?}", copy == n, copy);
    println!("{:?}", n.iter().rev().take(2).collect::<Vec<_>>());
    let s = &n[1..];
    println!("{:?}", s);
    println!("{:?}", NonEmpty::new(vec![]).is_none());
    let mut sorted = n.to_vec();
    sorted.sort();
    println!("{:?} {:?}", sorted, sorted.binary_search(&4));
}
