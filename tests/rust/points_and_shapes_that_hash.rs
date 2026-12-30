use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
#[derive(Debug, Clone, Copy)]
struct P {
    x: f64,
    y: f64,
}
impl PartialEq for P {
    fn eq(&self, o: &P) -> bool {
        self.x.to_bits() == o.x.to_bits() && self.y.to_bits() == o.y.to_bits()
    }
}
impl Eq for P {}
impl Hash for P {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.x.to_bits().hash(state);
        self.y.to_bits().hash(state);
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Shape {
    Dot(P),
    Line { a: P, b: P },
    Poly(Vec<P>),
}
struct ByPtr(Rc<String>);
impl PartialEq for ByPtr {
    fn eq(&self, o: &Self) -> bool {
        Rc::ptr_eq(&self.0, &o.0)
    }
}
impl Eq for ByPtr {}
impl Hash for ByPtr {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.len().hash(state);
    }
}
fn main() {
    let a = P { x: 1.0, y: 2.0 };
    let mut seen: HashMap<Shape, u32> = HashMap::new();
    for s in [
        Shape::Dot(a),
        Shape::Line { a, b: a },
        Shape::Dot(P { x: 1.0, y: 2.0 }),
        Shape::Poly(vec![a]),
        Shape::Poly(vec![a, a]),
        Shape::Poly(vec![a]),
    ] {
        *seen.entry(s).or_insert(0) += 1;
    }
    let counts: BTreeMap<String, u32> = seen.iter().map(|(k, v)| (format!("{k:?}"), *v)).collect();
    for (k, v) in &counts {
        println!("{k} {v}");
    }
    let s = Rc::new("a".to_string());
    let mut set = HashSet::new();
    println!(
        "{} {} {}",
        set.insert(ByPtr(s.clone())),
        set.insert(ByPtr(Rc::clone(&s))),
        set.insert(ByPtr(Rc::new("a".to_string())))
    );
    println!("{}", set.len());
    let mut both: HashSet<(P, u8)> = HashSet::new();
    both.insert((a, 1));
    both.insert((a, 1));
    both.insert((a, 2));
    println!("{} {}", both.len(), both.contains(&(a, 2)));
    println!("{:?}", both.remove(&(a, 1)));
}
