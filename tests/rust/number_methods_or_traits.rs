// Traits that give numbers functions by names which these have by themselves in Rust, and that do
// something else.

// The same name with another meaning: after a dot it is what the number has by itself, and the
// one of the trait goes by the name of the trait.
trait Named: Copy {
    fn asinh(self) -> f64;
    fn abs(self) -> i32;
    fn powf(self, by: f64) -> f64;
    fn digits(self) -> String;
}
impl Named for f64 {
    fn asinh(self) -> f64 { -1.0 }
    fn abs(self) -> i32 { 7 }
    fn powf(self, by: f64) -> f64 { by }
    fn digits(self) -> String { format!("digits of {:?}", self) }
}

// What takes a look is found first where only a look is at hand.
trait Looks {
    fn floor(&self) -> String;
    fn exp(&self) -> f64;
}
impl Looks for f64 {
    fn floor(&self) -> String { "the floor of the trait".to_string() }
    fn exp(&self) -> f64 { (*self).exp() }
}
fn looked_at(x: &f64) -> String { x.floor() }
fn by_itself(x: &f64) -> f64 { (*x).floor() }

// A body that the trait has for all goes on with the functions of the trait.
trait Shown: Copy {
    fn cosh(self) -> Self;
    fn sqrt(self) -> Self;
    fn wide(self) -> f64;
    fn both(self, other: Self) -> (Self, Self) { (self.cosh(), other.sqrt()) }
    fn chain(self) -> Self { let x = self; x.cosh().sqrt() }
    fn root(self) -> f64 { self.wide().sqrt() }
}
impl Shown for f32 {
    fn cosh(self) -> f32 { self + 100.0 }
    fn sqrt(self) -> f32 { self + 0.5 }
    fn wide(self) -> f64 { self as f64 }
}

fn main() {
    let x = -2.0_f64;
    println!("{:?} {:?} {:?} {}", x.asinh() < -1.4, x.abs(), 3.0_f64.powf(2.0), x.digits());
    println!("{:?} {:?} {:?}", Named::asinh(x), Named::abs(x), Named::powf(3.0_f64, 2.5));
    let p = (0.0_f64, [4.0_f64]);
    println!("{:?} {:?} {:?}", p.0.asinh(), p.1[0].abs(), (p.0 - 4.0).abs());
    println!("{} {:?} {:?} {:?}", looked_at(&1.5), by_itself(&1.5), 1.5_f64.floor(), 0.0_f64.exp());
    println!("{:?} {:?} {:?}", 9.0_f32.both(4.0), 1.0_f32.chain(), 9.0_f32.root());
    println!("{:?} {:?}", 0.0_f32.cosh(), 9.0_f32.sqrt());
}
