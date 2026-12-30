use std::collections::{BTreeMap, HashMap}; use std::fmt::{self, Debug};
#[derive(Clone)] struct Stack<T> { items: Vec<T> }
impl<T> fmt::Debug for Stack<T> where T: fmt::Debug { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "Stack")?; f.debug_list().entries(self.items.iter()).finish() } }
struct Pair<A, B>(A, B);
impl<A: Debug, B: Debug> Debug for Pair<A, B> { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{:?}=>{:?}", self.0, self.1) } }
#[derive(Debug, Clone)] struct Holder<T> { inner: Stack<T>, n: usize }
#[derive(PartialEq, Eq, Hash, PartialOrd, Ord, Clone, Copy)] struct Key(u8); impl Debug for Key { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "k{}", self.0) } }
fn show<T: Debug>(t: &T) -> String { format!("<{:?}>", t) }
fn show2(t: &dyn Debug) -> String { format!("<{:?}>", t) }
fn all(ts: &[&dyn Debug]) { for t in ts { print!("{:?};", t); } println!(); }
fn main() {
    let s = Stack { items: vec![1, 2, 3] }; println!("{:?} {:#?} {}", s, s, show(&s));
    let h = Holder { inner: Stack { items: vec!["a", "b"] }, n: 2 }; println!("{:?} {:#?}", h, h.clone());
    println!("{:?} {:?}", Pair(1, "x"), Pair(Some(1.5), Stack { items: vec!['c'] }));
    let m: BTreeMap<Key, Stack<i32>> = BTreeMap::from([(Key(1), Stack { items: vec![1] }), (Key(2), Stack { items: vec![] })]); println!("{:?} {:#?}", m, m);
    let hm = HashMap::from([(Key(9), Key(8))]); println!("{:?} {:?}", hm, hm.get(&Key(9)));
    println!("{} {}", show2(&Key(1)), show2(&s)); all(&[&Key(1), &1, &"x", &s]);
    let t = (Key(1), [Key(2), Key(3)]); println!("{:?} {0:?} {t:?} {t:#?}", Key(4));
    let r: Result<Key, Key> = Ok(Key(1)); println!("{:?} {:?} {:?}", r, r.as_ref().ok(), r.err());
    assert_eq!(Key(1), Key(1), "never {:?}", Key(2));
    println!("{:>8}|{:<8}|", format!("{:?}", Key(1)), show(&Key(2)));
    println!("{:?}", show(&vec![Key(1)]).len());
}
