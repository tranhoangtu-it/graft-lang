use std::fmt;
use std::ops::Deref;
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Slug(String);
impl Slug {
    fn new(s: &str) -> Self {
        Slug(s.trim().to_lowercase().replace(' ', "-"))
    }
}
impl Deref for Slug {
    type Target = str;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl fmt::Display for Slug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl AsRef<str> for Slug {
    fn as_ref(&self) -> &str {
        &self.0
    }
}
impl From<&str> for Slug {
    fn from(s: &str) -> Self {
        Slug::new(s)
    }
}
impl From<Slug> for String {
    fn from(s: Slug) -> String {
        s.0
    }
}
impl PartialEq<str> for Slug {
    fn eq(&self, o: &str) -> bool {
        self.0 == *o
    }
}
impl PartialEq<&str> for Slug {
    fn eq(&self, o: &&str) -> bool {
        self.0 == **o
    }
}
fn show(s: &str) -> usize {
    s.len()
}
fn all<S: AsRef<str>>(xs: &[S]) -> String {
    xs.iter()
        .map(|x| x.as_ref().to_string())
        .collect::<Vec<_>>()
        .join("/")
}
fn main() {
    let a = Slug::from("Hello World");
    let b: Slug = " Big Cat ".into();
    println!("{} {} {}", a, b.len(), show(&a));
    println!("{} {}", a == "hello-world", b == *"x");
    println!("{}", all(&[a.clone(), b.clone()]));
    println!("{:?} {:?}", a.split('-').collect::<Vec<_>>(), b.find('c'));
    println!("{}", a.as_ref().len() + a.chars().count());
    let mut v = vec![a.clone(), b];
    v.sort();
    println!("{:?}", v);
    println!("{:>14}|{:<14}|", a, a.to_uppercase());
    let s: String = a.into();
    println!("{}", s);
    if v[0].starts_with("big") && v[1].contains("world") {
        println!("both");
    }
    for s in &v {
        println!("{} {}", s, s.len());
    }
}
