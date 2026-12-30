mod m {
    pub fn step(x: i32) -> i32 {
        x + 1
    }
    pub fn apply(f: impl Fn(i32) -> i32) -> i32 {
        f(1)
    }
}
use m::{apply, step};
fn main() {
    let a = apply(step);
    let step = |x: i32| x * 10;
    println!("{} {}", a, apply(step));
    println!("{}", step(4));
    let r = {
        let step = 5;
        step + 1
    };
    println!("{r} {}", apply(|step| step - 1));
    println!("{}", m::step(1));
}
