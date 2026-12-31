use std::ops::{Deref, DerefMut};
struct Counted {
    text: String,
    reads: std::cell::Cell<u32>,
}
impl Deref for Counted {
    type Target = String;
    fn deref(&self) -> &String {
        self.reads.set(self.reads.get() + 1);
        &self.text
    }
}
impl DerefMut for Counted {
    fn deref_mut(&mut self) -> &mut String {
        &mut self.text
    }
}
fn main() {
    let mut c = Counted {
        text: "ab".to_string(),
        reads: std::cell::Cell::new(0),
    };
    println!("{} {}", c.len(), c.to_uppercase());
    c.push_str("cd");
    c.push('e');
    println!("{}", c.to_string());
    println!("{}", c.clone());
    let b: &str = &c;
    println!("{} {}", b, b.len());
    println!("{}", c.reads.get());
    println!("{}", c.chars().filter(|x| *x > 'b').count());
    if c.is_empty() {
        println!("empty");
    } else if c.starts_with("ab") {
        println!("yes");
    }
    match c.as_str() {
        "abcde" => println!("all"),
        _ => println!("other"),
    }
    c.clear();
    println!("[{}] {}", *c, c.reads.get());
}
