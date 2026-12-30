mod a {
    pub fn f() -> i32 {
        1
    }
    pub enum K {
        A,
        B,
    }
}
mod b {
    pub fn f() -> i32 {
        2
    }
}
fn one() -> i32 {
    use a::f;
    f()
}
fn two() -> i32 {
    use b::f;
    let x = f();
    {
        use a::f;
        x * 10 + f()
    }
}
fn name(k: &a::K) -> &'static str {
    use a::K::*;
    match k {
        A => "a",
        B => "b",
    }
}
fn main() {
    println!("{} {} {}{}", one(), two(), name(&a::K::A), name(&a::K::B));
    let c = || {
        use b::f as g;
        g() + 1
    };
    println!("{}", c());
}
