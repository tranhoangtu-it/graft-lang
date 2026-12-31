use std::fmt::{Debug, Display};
use std::ops::{Add, Mul};
#[derive(Debug, Clone, Copy, PartialEq)]
struct V(i32, i32);
impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        V(self.0 + o.0, self.1 + o.1)
    }
}
impl Mul<i32> for V {
    type Output = V;
    fn mul(self, k: i32) -> V {
        V(self.0 * k, self.1 * k)
    }
}
trait Named {
    fn name(&self) -> String;
    fn loud(&self) -> String {
        self.name().to_uppercase()
    }
}
impl Named for V {
    fn name(&self) -> String {
        format!("v{}", self.0)
    }
}
fn apply<T, F: Fn(T, T) -> T>(a: T, b: T, f: F) -> T {
    f(a, b)
}
fn show<T: Display + Debug>(t: T) -> String {
    format!("{t}/{t:?}")
}
fn main() {
    println!(
        "{:?} {:?}",
        apply(V(1, 2), V(3, 4), Add::add),
        apply(2, 3, Mul::mul)
    );
    println!("{:?}", <V as Add>::add(V(1, 1), V(2, 2)));
    println!("{:?}", <V as Mul<i32>>::mul(V(1, 1), 7));
    println!("{} {}", Named::name(&V(5, 0)), <V as Named>::loud(&V(6, 0)));
    println!(
        "{:?}",
        [V(1, 0), V(2, 0)]
            .iter()
            .map(Named::name)
            .collect::<Vec<_>>()
    );
    println!("{:?}", (1..=4).fold(1, Mul::mul));
    println!("{:?}", [1.0f64, 2.0].iter().copied().reduce(Add::add));
    println!("{}", show("x"));
    println!(
        "{:?}",
        ["b", "a"]
            .iter()
            .map(|s| ToOwned::to_owned(*s))
            .collect::<Vec<String>>()
    );
    let f: fn(&str) -> String = ToString::to_string;
    println!("{}", f("q"));
    println!(
        "{:?}",
        IntoIterator::into_iter(vec![1, 2])
            .map(|x| x + 1)
            .collect::<Vec<i32>>()
    );
}
