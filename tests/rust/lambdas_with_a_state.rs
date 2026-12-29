fn run(mut f: impl FnMut() -> i32) -> i32 { f(); f() }
fn main() {
    let mut c = 0;
    let mut inc = move || { c += 1; c };
    println!("{} {}", run(&mut inc), run(&mut inc));
    println!("{}", inc());
    let mut d = 10;
    let step = move || { d += 1; d };
    println!("{}", run(step));
    let mut e = 0;
    let mut own = || { e += 2; e };
    println!("{} {}", run(&mut own), run(&mut own));
    println!("{}", e);
}
