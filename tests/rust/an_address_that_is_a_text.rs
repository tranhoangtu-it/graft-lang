use std::fmt;
use std::ops::Deref;
struct Email(String);
impl Deref for Email {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}
impl fmt::Display for Email {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "<{}>", &**self)
    }
}
fn domain(s: &str) -> &str {
    s.split('@').nth(1).unwrap_or("")
}
fn main() {
    let e = Email("ann@site.org".to_string());
    println!("{} {}", e.len(), e.to_uppercase());
    println!("{}", e.starts_with("ann"));
    println!("{} {}", domain(&e), e);
    println!("{}", e.split('@').count());
    let s: &str = &e;
    println!("{}", s);
    println!("{}", e.chars().rev().collect::<String>());
}
