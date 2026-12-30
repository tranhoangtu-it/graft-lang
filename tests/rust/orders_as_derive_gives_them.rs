use std::cmp::{Ordering, Reverse};
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level { Low, Mid(u8), High { a: u8, b: u8 } }
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Version { major: u32, minor: u32, tag: String }
#[derive(Debug, PartialEq, PartialOrd)]
struct Reading { at: u32, value: f64 }
#[derive(Debug, PartialEq, Eq)]
struct ByLen(String);
impl PartialOrd for ByLen { fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) } }
impl Ord for ByLen { fn cmp(&self, other: &Self) -> Ordering { self.0.len().cmp(&other.0.len()).then_with(|| other.0.cmp(&self.0)) } }
fn main() {
    let levels = [Level::High { a: 1, b: 2 }, Level::Low, Level::Mid(3), Level::Mid(1), Level::High { a: 1, b: 1 }, Level::High { a: 0, b: 9 }];
    let mut sorted = levels.to_vec();
    sorted.sort();
    println!("{:?}", sorted);
    println!("{:?} {:?}", levels.iter().max(), levels.iter().min());
    println!("{} {}", Level::Low < Level::Mid(0), Level::Mid(200) < Level::High { a: 0, b: 0 });
    println!("{:?}", Level::Mid(2).cmp(&Level::Mid(2)));
    let v = |a: u32, b: u32, t: &str| Version { major: a, minor: b, tag: t.to_string() };
    let mut vs = vec![v(1, 2, "b"), v(1, 2, "a"), v(0, 9, "z"), v(1, 10, ""), v(1, 2, "ab")];
    vs.sort();
    println!("{:?}", vs.iter().map(|x| format!("{}.{}{}", x.major, x.minor, x.tag)).collect::<Vec<_>>());
    println!("{} {}", v(1, 2, "a") < v(1, 2, "ab"), v(2, 0, "") > v(1, 99, "zz"));
    println!("{:?}", v(1, 2, "a").cmp(&v(1, 2, "a")));
    println!("{:?}", vs.iter().max_by_key(|x| (x.minor, Reverse(x.tag.clone()))).map(|x| x.tag.clone()));
    let r = |at: u32, value: f64| Reading { at, value };
    println!("{:?} {:?}", r(1, 2.0).partial_cmp(&r(1, 3.0)), r(1, f64::NAN).partial_cmp(&r(1, 3.0)));
    println!("{:?} {:?}", r(0, f64::NAN).partial_cmp(&r(1, f64::NAN)), r(1, 2.0).partial_cmp(&r(1, 2.0)));
    println!("{} {} {}", r(1, f64::NAN) < r(2, 0.0), r(1, f64::NAN) <= r(1, f64::NAN), r(1, f64::NAN) == r(1, f64::NAN));
    let mut words: Vec<ByLen> = ["pear", "fig", "apple", "kiwi", "plum", "date"].iter().map(|s| ByLen(s.to_string())).collect();
    words.sort();
    println!("{:?}", words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>());
    println!("{:?} {:?}", words.iter().max().map(|w| &w.0), words.iter().min().map(|w| &w.0));
    println!("{} {}", ByLen("aa".into()) < ByLen("b".into()), ByLen("b".into()) < ByLen("a".into()));
    let (nothing, five): (Option<i32>, Option<i32>) = (None, Some(5));
    println!("{} {} {}", nothing < Some(0), five < nothing, Some(1) < Some(2));
    println!("{:?} {:?}", five.cmp(&nothing), nothing.cmp(&nothing));
    let ok: Result<i32, i32> = Ok(9);
    let err: Result<i32, i32> = Err(1);
    println!("{} {:?}", ok < err, ok.cmp(&Ok(3)));
    println!("{} {} {}", [1, 2][..] < [1, 2, 0][..], vec![1, 2, 3] < vec![1, 3], vec![2] > vec![1, 9, 9]);
    println!("{} {} {}", "abc" < "abd", "Zebra" < "apple", String::from("ab") < String::from("abc"));
    println!("{} {} {}", false < true, 'a' < 'b', 'Z' < 'a');
    println!("{} {}", (1, "b", 2.5) < (1, "b", 3.5), (2, "a") < (1, "z"));
    println!("{} {}", Reverse(3) < Reverse(2), Reverse("a") > Reverse("b"));
    println!("{} {}", Ordering::Less < Ordering::Equal, Ordering::Equal < Ordering::Greater);
    println!("{:?} {:?}", Ordering::Less.reverse(), Ordering::Equal.then(Ordering::Greater));
    println!("{:?} {:?}", Ordering::Less.then(Ordering::Greater), 1.cmp(&2).then_with(|| 5.cmp(&3)));
    println!("{} {} {}", 1.cmp(&2).is_lt(), 2.cmp(&2).is_le(), 3.cmp(&2).is_ge());
    let mut pairs = vec![(2, 'a'), (1, 'z'), (2, 'A'), (1, 'a')];
    pairs.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.cmp(&y.1)));
    println!("{:?}", pairs);
    pairs.sort_by_key(|p| (Reverse(p.1), p.0));
    println!("{:?}", pairs);
}
