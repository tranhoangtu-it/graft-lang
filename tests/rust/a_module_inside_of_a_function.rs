fn main() {
    mod helpers {
        pub const K: i32 = 3;
        pub fn times(x: i32) -> i32 {
            x * K
        }
        pub struct P {
            pub v: i32,
        }
        impl P {
            pub fn new(v: i32) -> P {
                P { v }
            }
        }
    }
    use helpers::{times, P};
    let p = P::new(2);
    println!("{} {}", times(4), p.v + helpers::K);
    let r = other(1);
    println!("{r}");
}
fn other(x: i32) -> i32 {
    mod deep {
        pub fn f(x: i32) -> i32 {
            x + 100
        }
    }
    deep::f(x)
}
