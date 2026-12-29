// Traits with constants and functions without a value, picked by a type parameter
use std::collections::HashMap;
use std::fmt::{Debug, Display};

trait Animal {
    const KIND: &'static str = "animal";
    const LEGS: u32;
    fn new(name: &str) -> Self;
    fn hi(&self) -> String;
    fn legs(&self) -> u32 { Self::LEGS }
}
struct Dog(String);
struct Hen { name: String, eggs: u32 }
impl Animal for Dog {
    const KIND: &'static str = "dog";
    const LEGS: u32 = 4;
    fn new(name: &str) -> Self { Dog(name.to_string()) }
    fn hi(&self) -> String { format!("wuff {}", self.0) }
}
impl Animal for Hen {
    const LEGS: u32 = 2;
    fn new(name: &str) -> Self { Hen { name: name.to_string(), eggs: name.len() as u32 } }
    fn hi(&self) -> String { format!("{} laid {}", self.name, self.eggs) }
}

fn make<A: Animal>(n: &str) -> A { A::new(n) }
fn kind<A: Animal>() -> String { format!("{} on {} legs", A::KIND, A::LEGS) }
fn first<T: Clone, F: Fn(&T) -> bool>(v: &[T], f: F) -> Option<T> { v.iter().find(|x| f(x)).cloned() }
fn zero<T: Default>() -> T { T::default() }
fn herd<A: Animal>(names: &[&str]) -> Vec<A> { names.iter().map(|n| A::new(n)).collect() }

trait Unit { const NAME: &'static str; const FACTOR: f64; fn of(v: f64) -> Self; fn value(&self) -> f64; }
#[derive(Debug, Clone, Copy, PartialEq)] struct Meter(f64);
#[derive(Debug, Clone, Copy, PartialEq)] struct Foot(f64);
impl Unit for Meter { const NAME: &'static str = "m"; const FACTOR: f64 = 1.0; fn of(v: f64) -> Self { Meter(v) } fn value(&self) -> f64 { self.0 } }
impl Unit for Foot { const NAME: &'static str = "ft"; const FACTOR: f64 = 0.3048; fn of(v: f64) -> Self { Foot(v) } fn value(&self) -> f64 { self.0 } }
fn convert<A: Unit, B: Unit>(a: &A) -> B { B::of(a.value() * A::FACTOR / B::FACTOR) }
fn show<U: Unit>(u: &U) -> String { format!("{:.2}{}", u.value(), U::NAME) }

struct Cache<K, V> { items: HashMap<K, V>, hits: u32 }
impl<K: std::hash::Hash + Eq + Clone + Display, V: Clone + Debug> Cache<K, V> {
    fn new() -> Self { Cache { items: HashMap::new(), hits: 0 } }
    fn get<F>(&mut self, key: K, make: F) -> V where F: Fn(&K) -> V {
        if let Some(v) = self.items.get(&key) { self.hits += 1; return v.clone(); }
        let v = make(&key);
        self.items.insert(key.clone(), v.clone());
        v
    }
}

fn main() {
    println!("{}", make::<Dog>("rex").hi());
    let h = make::<Hen>("berta");
    println!("{} {} {}", h.hi(), h.legs(), kind::<Hen>());
    println!("{}", kind::<Dog>());
    println!("{:?}", first::<i32, _>(&[1, 2, 3], |x| *x > 1));
    println!("{:?} {:?} {:?}", zero::<i32>(), zero::<String>(), zero::<Vec<u8>>());
    let hens: Vec<Hen> = herd(&["a", "bcd"]);
    println!("{}", hens.iter().map(|h| h.eggs).sum::<u32>());
    let f: Foot = convert(&Meter(3.0));
    println!("{} = {}", show(&f), show(&convert::<Foot, Meter>(&f)));
    println!("{} {:?}", Foot::NAME, Meter::of(1.5));
    let mut cache: Cache<String, usize> = Cache::new();
    for w in ["one", "three", "one", "two", "one"] { print!("{} ", cache.get(w.to_string(), |k| k.len())); }
    println!("hits {}", cache.hits);
}
