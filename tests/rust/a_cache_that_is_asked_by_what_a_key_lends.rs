use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;
struct Cache<K, V> {
    map: HashMap<K, V>,
    hits: u32,
}
impl<K: Hash + Eq + Clone, V: Clone> Cache<K, V> {
    fn new() -> Self {
        Cache {
            map: HashMap::new(),
            hits: 0,
        }
    }
    fn put(&mut self, k: K, v: V) {
        self.map.insert(k, v);
    }
    fn get<Q>(&mut self, k: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        if self.map.contains_key(k) {
            self.hits += 1;
        }
        self.map.get(k)
    }
    fn has<Q: ?Sized + Hash + Eq>(&self, k: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.map.contains_key(k)
    }
}
#[derive(Default, Debug)]
struct Opts {
    width: Option<u32>,
    title: Option<String>,
}
impl Opts {
    fn width(mut self, w: impl Into<Option<u32>>) -> Self {
        self.width = w.into();
        self
    }
    fn title(mut self, t: impl Into<String>) -> Self {
        self.title = Some(t.into());
        self
    }
}
fn main() {
    let mut c: Cache<String, i32> = Cache::new();
    c.put("a".to_string(), 1);
    println!("{:?}", c.get("a"));
    println!("{:?}", c.has("b"));
    println!("{:?}", c.get(&"a".to_string()));
    println!("{}", c.hits);
    println!("{:?}", Opts::default().width(5).title("x"));
    println!("{:?}", Opts::default().width(None).title(String::from("y")));
    println!("{:?}", Opts::default().width(Some(9)));
}
