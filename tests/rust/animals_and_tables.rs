use std::collections::BTreeMap;
use std::fmt::{self, Debug, Display};
trait Animal { fn name(&self) -> String; fn noise(&self) -> &'static str { "..." } fn speak(&self) -> String { format!("{} says {}", self.name(), self.noise()) } }
#[derive(Clone)] struct Dog { name: String } struct Cat;
impl Animal for Dog { fn name(&self) -> String { self.name.clone() } fn noise(&self) -> &'static str { "woof" } }
impl Animal for Cat { fn name(&self) -> String { "cat".into() } }
fn loudest(all: &[Box<dyn Animal>]) -> Option<&Box<dyn Animal>> { all.iter().max_by_key(|a| a.noise().len()) }
fn describe<T: Debug + ?Sized>(x: &T) -> String { format!("<{:?}>", x) }
fn pair<A: Display, B: Display>(a: A, b: B) -> impl Display { format!("{a}/{b}") }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)] enum Suit { Clubs = 1, Hearts = 4 }
impl TryFrom<i32> for Suit { type Error = String; fn try_from(v: i32) -> Result<Self, Self::Error> { match v { 1 => Ok(Suit::Clubs), 4 => Ok(Suit::Hearts), _ => Err(format!("bad suit {v}")) } } }
impl std::str::FromStr for Suit { type Err = String; fn from_str(s: &str) -> Result<Self, String> { match s.to_lowercase().as_str() { "clubs" => Ok(Self::Clubs), "hearts" => Ok(Self::Hearts), other => Err(other.to_string()) } } }
struct Table(Vec<(String, f64)>);
impl fmt::Display for Table { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { for (i, (k, v)) in self.0.iter().enumerate() { if i > 0 { writeln!(f)?; } write!(f, "{:<8}{:>8.2}", k, v)?; } Ok(()) } }
impl IntoIterator for Table { type Item = (String, f64); type IntoIter = std::vec::IntoIter<(String, f64)>; fn into_iter(self) -> Self::IntoIter { self.0.into_iter() } }
impl FromIterator<(String, f64)> for Table { fn from_iter<I: IntoIterator<Item = (String, f64)>>(it: I) -> Self { Table(it.into_iter().collect()) } }
impl Extend<(String, f64)> for Table { fn extend<I: IntoIterator<Item = (String, f64)>>(&mut self, it: I) { for x in it { self.0.push(x); } } }
fn main() {
    let all: Vec<Box<dyn Animal>> = vec![Box::new(Cat), Box::new(Dog { name: "rex".to_string() })];
    for a in all.iter() { println!("{}", a.speak()); } println!("{}", loudest(&all).map(|a| a.name()).unwrap_or_default());
    println!("{} {} {}", describe("hi"), describe(&[1, 2][..]), describe(&Some('x'))); println!("{}", pair(1, "b"));
    println!("{:?} {:?} {}", Suit::try_from(4), Suit::try_from(5), Suit::Hearts as i32); println!("{:?} {:?}", "Clubs".parse::<Suit>(), "x".parse::<Suit>());
    let s: Result<Suit, _> = 1.try_into(); println!("{:?} {}", s, Suit::Clubs < Suit::Hearts);
    let mut t: Table = vec![("a".to_string(), 1.5), ("bb".to_string(), 22.333)].into_iter().collect(); t.extend(vec![("c".to_string(), 3.0)]); println!("{}", t); let sum: f64 = t.into_iter().map(|(_, v)| v).sum(); println!("{:.3}", sum);
    let mut m: BTreeMap<Suit, Vec<u8>> = BTreeMap::new(); m.entry(Suit::Hearts).or_default().extend([3, 1, 2]); m.entry(Suit::Clubs).or_insert_with(Vec::new).push(9); for (k, v) in &mut m { v.sort(); println!("{:?} {:?}", k, v); } if let Some((k, _)) = m.iter().next_back() { println!("{:?}", k); }
}
