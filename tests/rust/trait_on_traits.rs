// Traits that build on each other, and objects that become those of a wider trait
use std::fmt::{Debug, Display, Formatter, Result as FmtResult};

trait Entity: Debug { fn id(&self) -> u32; fn rename(&mut self, id: u32); }
trait Named: Entity { fn name(&self) -> String; }
trait Priced: Entity { fn price(&self) -> f64; fn discount(&mut self, by: f64); }
trait Product: Named + Priced + Display {
    fn label(&self) -> String { format!("{}#{} {:.2}", self.name(), self.id(), self.price()) }
}

#[derive(Debug, Clone)]
struct Tea { id: u32, grams: u32, price: f64 }
#[derive(Debug, Clone)]
struct Cup { id: u32, tags: Vec<String> }

impl Entity for Tea { fn id(&self) -> u32 { self.id } fn rename(&mut self, id: u32) { self.id = id; } }
impl Named for Tea { fn name(&self) -> String { format!("tea {}g", self.grams) } }
impl Priced for Tea { fn price(&self) -> f64 { self.price } fn discount(&mut self, by: f64) { self.price *= 1.0 - by; } }
impl Display for Tea { fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult { write!(f, "a bag of {} grams", self.grams) } }
impl Product for Tea {}

impl Entity for Cup { fn id(&self) -> u32 { self.id } fn rename(&mut self, id: u32) { self.id = id; self.tags.push(format!("was {}", id)); } }
impl Named for Cup { fn name(&self) -> String { "cup".to_string() } }
impl Priced for Cup { fn price(&self) -> f64 { 3.0 + self.tags.len() as f64 } fn discount(&mut self, _by: f64) { self.tags.pop(); } }
impl Display for Cup { fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult { write!(f, "cup [{}]", self.tags.join(",")) } }
impl Product for Cup { fn label(&self) -> String { format!("CUP {}", self.id()) } }

fn id_of(e: &dyn Entity) -> u32 { e.id() }
fn name_of(n: &dyn Named) -> String { format!("{}:{}", n.id(), n.name()) }
fn cheaper(p: &mut dyn Priced) -> f64 { p.discount(0.5); p.price() }
fn renumber(all: &mut [Box<dyn Product>]) { for (i, p) in all.iter_mut().enumerate() { p.rename(100 + i as u32); } }
fn sum(all: &[Box<dyn Product>]) -> f64 { all.iter().map(|p| p.price()).sum() }
fn generic<P: Product + ?Sized>(p: &P) -> String { format!("{} / {}", p.label(), p) }
fn as_named(p: Box<dyn Product>) -> Box<dyn Named> { p }

fn main() {
    let mut all: Vec<Box<dyn Product>> = vec![
        Box::new(Tea { id: 1, grams: 50, price: 4.5 }),
        Box::new(Cup { id: 2, tags: vec!["blue".to_string(), "big".to_string()] }),
    ];
    for p in &all { println!("{} | {} | {:?} | {}", p.label(), p, p, p.name()); }
    println!("{:.3}", sum(&all));
    renumber(&mut all);
    for p in all.iter() { println!("{} {}", id_of(p.as_ref()), name_of(p.as_ref())); }
    for p in all.iter_mut() { println!("{:.2}", cheaper(p.as_mut())); }
    println!("{}", generic(all[1].as_ref()));
    println!("{}", generic(&Tea { id: 9, grams: 1, price: 1.0 }));
    let cup = all.pop().unwrap();
    let named: Box<dyn Named> = as_named(cup);
    println!("{} {:?}", named.name(), named);
    let entities: Vec<Box<dyn Entity>> = vec![named, Box::new(Tea { id: 7, grams: 2, price: 0.1 })];
    println!("{:?}", entities.iter().map(|e| e.id()).collect::<Vec<_>>());
    let e: &dyn Entity = entities[1].as_ref();
    println!("{:?}", e);
}
