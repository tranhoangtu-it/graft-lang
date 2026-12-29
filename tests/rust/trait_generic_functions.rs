// One function for concrete values, objects and lists of either; dyn and generic side by side
use std::fmt::Debug;

trait Animal {
    fn name(&self) -> String;
    fn noise(&self) -> String;
    fn feed(&mut self, food: u32) -> u32;
}
#[derive(Debug, Clone, PartialEq)]
struct Cat { lives: u8, fed: u32 }
#[derive(Debug, Clone, PartialEq)]
struct Cow { fed: u32 }

impl Animal for Cat {
    fn name(&self) -> String { format!("cat with {} lives", self.lives) }
    fn noise(&self) -> String { "meow".to_string() }
    fn feed(&mut self, food: u32) -> u32 { let eaten = food.min(2); self.fed += eaten; food - eaten }
}
impl Animal for Cow {
    fn name(&self) -> String { "cow".to_string() }
    fn noise(&self) -> String { "moo".to_string() }
    fn feed(&mut self, food: u32) -> u32 { self.fed += food; 0 }
}

fn chorus(animals: &[Box<dyn Animal>]) -> String { animals.iter().map(|a| a.noise()).collect::<Vec<_>>().join(" ") }
fn feed_dyn(a: &mut dyn Animal, food: u32) -> u32 { a.feed(food) }
fn feed_gen<A: Animal>(a: &mut A, food: u32) -> u32 { a.feed(food) }
fn feed_any(a: &mut impl Animal, food: u32) -> u32 { a.feed(food) + 100 }
fn feed_all(all: &mut [Box<dyn Animal>], mut food: u32) -> u32 { for a in all.iter_mut() { food = feed_dyn(a.as_mut(), food); } food }
fn louder<A>(a: &A) -> String where A: Animal + Debug { format!("{:?} says {}!", a, a.noise().to_uppercase()) }
fn swap_names(a: &dyn Animal, b: &dyn Animal) -> (String, String) { (b.name(), a.name()) }
fn boxed<A: Animal + 'static>(a: A) -> Box<dyn Animal> { Box::new(a) }
fn both<A: Animal, B: Animal>(a: A, b: B) -> String { format!("{}/{}", a.noise(), b.noise()) }

struct Farm<A: Animal> { star: A, others: Vec<Box<dyn Animal>> }
impl<A: Animal + Clone> Farm<A> {
    fn new(star: A) -> Self { Farm { star, others: Vec::new() } }
    fn add(&mut self, a: impl Animal + 'static) -> usize { self.others.push(Box::new(a)); self.others.len() }
    fn parade(&self) -> Vec<String> {
        let mut names = vec![self.star.name()];
        names.extend(self.others.iter().map(|o| o.name()));
        names
    }
    fn star(&self) -> A { self.star.clone() }
}

fn main() {
    let mut cat = Cat { lives: 9, fed: 0 };
    let mut cow = Cow { fed: 1 };
    println!("{}", feed_dyn(&mut cat, 5));
    println!("{}", feed_gen(&mut cat, 1));
    println!("{}", feed_any(&mut cow, 7));
    println!("{:?} {:?}", cat, cow);
    println!("{}", louder(&cat));
    println!("{:?}", swap_names(&cat, &cow));
    let mut all: Vec<Box<dyn Animal>> = vec![boxed(cat.clone()), boxed(cow.clone()), Box::new(Cat { lives: 1, fed: 0 })];
    println!("{}", chorus(&all));
    println!("{}", feed_all(&mut all, 3));
    println!("{}", feed_all(&mut all, 1));
    println!("{}", both(cat.clone(), cow.clone()));
    let mut farm = Farm::new(cow);
    println!("{} {}", farm.add(cat), farm.add(Cow { fed: 0 }));
    println!("{:?} {:?}", farm.parade(), farm.star());
    let names: Vec<String> = all.iter().map(|a| a.name()).collect();
    println!("{}", names.join(", "));
    let refs: Vec<&dyn Animal> = all.iter().map(|b| b.as_ref()).collect();
    println!("{}", refs.len());
    for (i, a) in refs.iter().enumerate() { print!("{}{} ", i, a.noise()); }
    println!();
}

