trait Animal { fn name(&self) -> String; }
struct Dog;
impl Dog { fn name(&self) -> String { "inherent dog".into() } }
impl Animal for Dog { fn name(&self) -> String { "trait dog".into() } }
trait Pilot { fn fly(&self) -> &'static str; }
trait Wizard { fn fly(&self) -> &'static str; }
struct Human;
impl Pilot for Human { fn fly(&self) -> &'static str { "captain speaking" } }
impl Wizard for Human { fn fly(&self) -> &'static str { "up" } }
impl Human { fn fly(&self) -> &'static str { "waving arms" } }
trait Baby { fn baby_name() -> String; }
impl Dog { fn baby_name() -> String { "Spot".into() } }
impl Baby for Dog { fn baby_name() -> String { "puppy".into() } }
fn via_dyn(a: &dyn Animal) -> String { a.name() }
fn via_gen<T: Animal>(a: &T) -> String { a.name() }
fn main() {
    println!("t2 {}", Dog.name());
    println!("t3 {}", Animal::name(&Dog));
    println!("t4 {}", <Dog as Animal>::name(&Dog));
    println!("t5 {} {}", via_dyn(&Dog), via_gen(&Dog));
    let h = Human;
    println!("t7 {} | {} | {}", h.fly(), Pilot::fly(&h), Wizard::fly(&h));
    println!("t8 {} {}", Dog::baby_name(), <Dog as Baby>::baby_name());
}
