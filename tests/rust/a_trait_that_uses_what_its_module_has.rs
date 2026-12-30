trait Greeter {
    fn name(&self) -> String;
    fn greet(&self) -> String {
        format!("{} {}", prefix(), self.name())
    }
}
fn prefix() -> &'static str {
    "root"
}
mod loud {
    use super::Greeter;
    pub struct Dog;
    fn prefix() -> &'static str {
        "loud"
    }
    impl Greeter for Dog {
        fn name(&self) -> String {
            format!("dog {}", prefix())
        }
    }
    pub trait Extra {
        fn extra(&self) -> String {
            tail()
        }
    }
    fn tail() -> String {
        "tail".into()
    }
    impl Extra for Dog {}
}
struct Cat;
fn tail() -> String {
    "root tail".into()
}
impl Greeter for Cat {
    fn name(&self) -> String {
        tail()
    }
}
impl loud::Extra for Cat {}
fn main() {
    use loud::Extra;
    let d = loud::Dog;
    println!(
        "{} | {} | {} | {}",
        d.greet(),
        Cat.greet(),
        d.extra(),
        Cat.extra()
    );
}
