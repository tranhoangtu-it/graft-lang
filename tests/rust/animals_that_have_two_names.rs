use std::fmt;
trait Animal { fn name(&self) -> String; fn noise(&self) -> String; fn legs(&self) -> u32 { 4 } fn speak(&self) -> String { format!("{} says {}", self.name(), self.noise()) } }
trait Swimmer { fn name(&self) -> String { "swimmer".to_string() } fn swim(&self) -> String { format!("{} swims", self.name()) } }
#[derive(Clone)] struct Duck { tag: u8 } struct Dog(String);
impl Animal for Duck { fn name(&self) -> String { format!("duck{}", self.tag) } fn noise(&self) -> String { "quack".into() } fn legs(&self) -> u32 { 2 } }
impl Swimmer for Duck {}
impl Animal for Dog { fn name(&self) -> String { self.0.clone() } fn noise(&self) -> String { "woof".into() } }
impl Swimmer for Dog { fn name(&self) -> String { format!("{} the wet", self.0) } }
impl Dog { fn name(&self) -> &str { &self.0 } }
impl fmt::Display for dyn Animal { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "[{}:{}]", self.name(), self.legs()) } }
struct Zoo { all: Vec<Box<dyn Animal>> }
impl Zoo { fn new() -> Self { Self { all: vec![] } } fn with(mut self, a: impl Animal + 'static) -> Self { self.all.push(Box::new(a)); self } fn legs(&self) -> u32 { self.all.iter().map(|a| a.legs()).sum() } fn loudest(&self) -> Option<&dyn Animal> { self.all.iter().map(|a| a.as_ref()).max_by_key(|a| a.noise().len()) } }
fn meet<A: Animal + Swimmer>(a: &A) -> String { format!("{} / {} / {}", Animal::name(a), Swimmer::name(a), a.swim()) }
fn main() { let d = Duck { tag: 7 }; let g = Dog("Rex".to_string()); println!("{}", meet(&d)); println!("{}", meet(&g)); println!("{} {}", g.name(), <Dog as Animal>::name(&g)); println!("{} | {}", d.speak(), g.speak()); let z = Zoo::new().with(d.clone()).with(g).with(Duck { tag: 9 }); println!("{}", z.legs()); for a in &z.all { print!("{} ", a); } println!(); if let Some(a) = z.loudest() { println!("{}", a.name()); } }