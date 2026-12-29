use std::fmt::{self, Debug, Display};

// supertraits, Display and Debug, generic functions, by-value self, state machines
trait Named { fn name(&self) -> String; }
trait Animal: Named + Debug { fn legs(&self) -> u32; fn speak(&self) -> String { format!("{} with {} legs", self.name(), self.legs()) } }
#[derive(Debug, Clone, PartialEq)]
struct Dog { age: u8 }
#[derive(Debug)]
struct Bird(String);
impl Named for Dog { fn name(&self) -> String { "dog".into() } }
impl Named for Bird { fn name(&self) -> String { self.0.clone() } }
impl Animal for Dog { fn legs(&self) -> u32 { 4 } }
impl Animal for Bird { fn legs(&self) -> u32 { 2 } fn speak(&self) -> String { "tweet".to_string() } }

trait Item: Display { fn price(&self) -> u32; }
struct Pen;
struct Book { title: String, pages: u32 }
impl fmt::Display for Pen { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "a pen") } }
impl fmt::Display for Book { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "\"{}\" ({} p.)", self.title, self.pages) } }
impl Item for Pen { fn price(&self) -> u32 { 2 } }
impl Item for Book { fn price(&self) -> u32 { self.pages / 10 } }

trait State {
    fn next(self: Box<Self>, input: char) -> Box<dyn State>;
    fn label(&self) -> &'static str;
    fn is_done(&self) -> bool { false }
}
struct Start;
struct Reading { seen: String }
struct Done { text: String }
impl State for Start {
    fn next(self: Box<Self>, input: char) -> Box<dyn State> { if input == '"' { Box::new(Reading { seen: String::new() }) } else { self } }
    fn label(&self) -> &'static str { "start" }
}
impl State for Reading {
    fn next(mut self: Box<Self>, input: char) -> Box<dyn State> {
        if input == '"' { return Box::new(Done { text: self.seen }); }
        self.seen.push(input);
        self
    }
    fn label(&self) -> &'static str { "reading" }
}
impl State for Done {
    fn next(self: Box<Self>, _input: char) -> Box<dyn State> { self }
    fn label(&self) -> &'static str { if self.text.len() > 3 { "done, long" } else { "done, short" } }
    fn is_done(&self) -> bool { true }
}

struct Post { state: Option<Box<dyn State>>, count: usize }
impl Post {
    fn new() -> Post { Post { state: Some(Box::new(Start)), count: 0 } }
    fn feed(&mut self, c: char) {
        if let Some(s) = self.state.take() { self.state = Some(s.next(c)); self.count += 1; }
    }
    fn label(&self) -> String { self.state.as_ref().unwrap().label().to_string() }
}

fn show<T: Animal>(a: &T) -> String { a.speak() }
fn show_any<T: Animal + ?Sized>(a: &T) -> String { format!("{} / {}", a.speak(), a.legs()) }
fn show_impl(a: &impl Animal) -> u32 { a.legs() * 2 }
fn total(items: &[Box<dyn Item>]) -> u32 { items.iter().map(|i| i.price()).sum() }
fn make_animal(n: u8) -> impl Animal { Dog { age: n } }

fn main() {
    let zoo: Vec<Box<dyn Animal>> = vec![Box::new(Dog { age: 3 }), Box::new(Bird("wren".to_string()))];
    for a in &zoo { println!("{} | {} | {:?} | {}", a.speak(), a.name(), a, a.legs()); }
    println!("{:?}", zoo);
    println!("{} {}", show(&Dog { age: 1 }), show_any(zoo[1].as_ref()));
    println!("{} {:?}", show_impl(&Bird("x".into())), make_animal(7));
    let items: Vec<Box<dyn Item>> = vec![Box::new(Pen), Box::new(Book { title: "Rust".into(), pages: 300 })];
    for i in items.iter() { println!("{} costs {}; [{:>5}]", i, i.price(), i.price()); }
    println!("{}", total(&items));
    println!("{}", items.iter().map(|i| i.to_string()).collect::<Vec<_>>().join("; "));
    let mut post = Post::new();
    for c in "ab\"hello\"z".chars() { post.feed(c); print!("{} ", post.label()); }
    println!("{} {}", post.count, post.state.as_ref().map(|s| s.is_done()).unwrap_or(false));
    let mut s: Box<dyn State> = Box::new(Start);
    for c in "\"xy\"".chars() { s = s.next(c); }
    println!("{}", s.label());
    let shown: Vec<Box<dyn Display>> = vec![Box::new(1), Box::new("two"), Box::new(3.5), Box::new('c'), Box::new(String::from("s"))];
    for x in &shown { print!("{} ", x); }
    println!();
    let d: Vec<Box<dyn Debug>> = vec![Box::new(1), Box::new("two"), Box::new(3.0), Box::new(vec![1, 2]), Box::new(Some("x"))];
    println!("{:?}", d);
}
