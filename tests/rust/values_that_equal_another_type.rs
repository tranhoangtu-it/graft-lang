#[derive(Debug, Clone, PartialEq, Eq)]
struct Name(String);
impl PartialEq<str> for Name {
    fn eq(&self, o: &str) -> bool {
        self.0 == o
    }
}
impl PartialEq<&str> for Name {
    fn eq(&self, o: &&str) -> bool {
        self.0 == *o
    }
}
impl PartialEq<Name> for str {
    fn eq(&self, o: &Name) -> bool {
        *self == o.0
    }
}
#[derive(Debug, Clone, Copy)]
struct Meters(f64);
impl PartialEq for Meters {
    fn eq(&self, o: &Meters) -> bool {
        (self.0 - o.0).abs() < 1e-3
    }
}
impl PartialEq<f64> for Meters {
    fn eq(&self, o: &f64) -> bool {
        (self.0 - *o).abs() < 1e-3
    }
}
fn main() {
    let n = Name("ann".to_string());
    println!("{} {}", n == "ann", n == *"bob");
    println!("{}", n != "bob");
    println!("{}", n == Name("ann".into()));
    println!("{}", Meters(1.0) == Meters(1.00001));
    println!("{} {}", Meters(1.0) == 1.0, Meters(2.0) != 1.0);
    assert_eq!(n, "ann");
}
