use std::fmt;
use std::ops::Deref;
#[derive(Debug, Clone)]
struct Name(String);
impl Deref for Name {
    type Target = String;
    fn deref(&self) -> &String {
        &self.0
    }
}
impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "N<{}>", self.0)
    }
}
struct View<'a> {
    name: &'a Name,
    own: Name,
}
impl<'a> View<'a> {
    fn lent(&self) -> &Name {
        self.name
    }
    fn made(&self) -> Name {
        Name(format!("{}!", self.name.0))
    }
}
fn main() {
    let n = Name("q".into());
    let v = View {
        name: &n,
        own: Name("o".into()),
    };
    println!("{} {}", *v.name, **v.name);
    println!("{} {}", v.own, *v.own);
    println!("{} {}", *v.lent(), **v.lent());
    println!("{} {}", v.made(), *v.made());
    println!("{} {}", v.name.len(), v.lent().len());
    let r = &n;
    println!("{} {} {}", *r, **r, r);
}
