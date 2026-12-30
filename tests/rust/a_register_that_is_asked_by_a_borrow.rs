use std::borrow::Borrow;
use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;
struct Reg<K, V> {
    by: HashMap<K, V>,
    order: Vec<K>,
}
impl<K, V> Reg<K, V>
where
    K: Hash + Eq + Clone,
{
    fn new() -> Self {
        Reg {
            by: HashMap::new(),
            order: Vec::new(),
        }
    }
    fn add(&mut self, k: K, v: V) -> Option<V> {
        if !self.by.contains_key(&k) {
            self.order.push(k.clone());
        }
        self.by.insert(k, v)
    }
    fn get<Q>(&self, k: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.by.get(k)
    }
    fn drop_one<Q>(&mut self, k: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: ?Sized + Hash + Eq,
    {
        let had = self.by.remove(k).is_some();
        if had {
            self.order.retain(|x| x.borrow() != k);
        }
        had
    }
}
fn look<'a, Q: ?Sized + Ord>(m: &'a BTreeMap<String, i32>, k: &Q) -> Option<&'a i32>
where
    String: Borrow<Q>,
{
    m.get(k)
}
fn main() {
    let mut r: Reg<String, u32> = Reg::new();
    r.add("a".into(), 1);
    r.add("b".into(), 2);
    println!("{:?} {:?}", r.add("a".into(), 5), r.get("a"));
    println!(
        "{} {} {:?}",
        r.drop_one("a"),
        r.drop_one(&"zz".to_string()),
        r.order
    );
    let mut n: Reg<u32, &str> = Reg::new();
    n.add(7, "seven");
    println!("{:?} {:?}", n.get(&7), n.get(&8));
    let mut m = BTreeMap::new();
    m.insert("k".to_string(), 3);
    println!("{:?} {:?}", look(&m, "k"), look(&m, &"q".to_string()));
}
