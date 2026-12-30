use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
struct L(Vec<i32>); impl fmt::Debug for L { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.debug_list().entries(self.0.iter()).finish() } }
struct L2(Vec<String>); impl fmt::Debug for L2 { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.debug_list().entries(&self.0).entry(&1).finish() } }
struct S(BTreeSet<char>); impl fmt::Debug for S { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.debug_set().entries(self.0.iter()).finish() } }
struct M(BTreeMap<String, Vec<i32>>); impl fmt::Debug for M { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.debug_map().entries(self.0.iter()).finish() } }
struct M2(Vec<(i32, char)>); impl fmt::Debug for M2 { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.debug_map().entries(self.0.iter().map(|(k, v)| (k, v))).finish() } }
struct M3(Vec<(i32, char)>); impl fmt::Debug for M3 { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { let mut m = f.debug_map(); for (k, v) in &self.0 { m.entry(k, v); } m.finish() } }
struct T3(i32, String, Option<f32>); impl fmt::Debug for T3 { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.debug_tuple("T3").field(&self.0).field(&self.1).field(&self.2).finish() } }
struct V { a: i32, b: Option<i32> }
impl fmt::Debug for V { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { let mut d = f.debug_struct("V"); d.field("a", &self.a); if let Some(b) = &self.b { d.field("b", b); } d.finish() } }
struct Q(VecDeque<u8>); impl fmt::Debug for Q { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.debug_list().entries(self.0.iter().map(|x| x + 1)).finish() } }
struct Sq(Vec<i32>); impl fmt::Debug for Sq { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("Sq")?; f.debug_list().entries(self.0.iter().rev()).finish()?; write!(f, "!") } }
fn main() {
    let l = L(vec![1, 2]); println!("{:?} {:#?} {:?}", l, l, L(vec![]));
    let l = L2(vec!["a".into()]); println!("{:?} {:#?}", l, l);
    let s = S("hello".chars().collect()); println!("{:?} {:#?}", s, s);
    let m = M(BTreeMap::from([("a".to_string(), vec![1]), ("b".to_string(), vec![])])); println!("{:?} {:#?}", m, m);
    let m = M2(vec![(1, 'a'), (2, 'b')]); println!("{:?} {:#?}", m, m);
    let m = M3(vec![(1, 'a'), (2, 'b')]); println!("{:?} {:#?}", m, m);
    let t = T3(1, "x".into(), Some(1.5)); println!("{:?} {:#?} {:.2?} {:4?}", t, t, t, t);
    println!("{:?} {:?} {:#?}", V { a: 1, b: None }, V { a: 1, b: Some(2) }, vec![V { a: 1, b: Some(2) }]);
    println!("{:?} {:?} {:#?}", Q(VecDeque::from(vec![1, 2])), Sq(vec![1, 2]), Some(Sq(vec![1, 2])));
}
