mod shapes {
    use std::fmt;
    pub const N: i32 = 3;
    pub static GREETING: &str = "hello";
    pub type Pair = (i32, i32);
    #[derive(Debug, Clone, PartialEq)]
    pub struct Sq {
        pub side: f64,
        name: String,
    }
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub enum Kind {
        Round,
        Flat(i32),
        Deep { by: u8 },
    }
    pub trait Area {
        fn area(&self) -> f64;
        fn twice(&self) -> f64 {
            helper(self.area())
        }
    }
    impl Sq {
        pub fn new(side: f64) -> Self {
            Sq {
                side,
                name: format!("s{}", side),
            }
        }
        pub fn name(&self) -> &str {
            &self.name
        }
    }
    impl Area for Sq {
        fn area(&self) -> f64 {
            self.side * self.side
        }
    }
    impl fmt::Display for Sq {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "[{} {}]", self.name, self.side)
        }
    }
    fn helper(x: f64) -> f64 {
        x * 2.0
    }
    pub fn swap(p: Pair) -> Pair {
        (p.1, p.0)
    }
    pub mod inner {
        pub fn f() -> i32 {
            super::N + self::g() + crate::shapes::inner::g()
        }
        fn g() -> i32 {
            100
        }
        pub mod deeper {
            pub fn h() -> i32 {
                super::super::N * super::f()
            }
        }
    }
}
use shapes::{Area, Kind, Sq};
fn main() {
    let s = Sq::new(2.5);
    println!("{} {} {} {:?}", s, s.area(), s.twice(), s);
    println!("{} {} {}", s.name(), shapes::N, shapes::GREETING);
    println!("{:?} {}", shapes::swap((1, 2)), shapes::inner::f());
    println!("{}", shapes::inner::deeper::h());
    let ks = vec![Kind::Deep { by: 3 }, Kind::Flat(2), shapes::Kind::Round];
    let mut ks = ks;
    ks.sort();
    println!("{:?}", ks);
    for k in &ks {
        println!(
            "{}",
            match k {
                Kind::Round => "r".to_string(),
                shapes::Kind::Flat(n) => format!("f{n}"),
                Kind::Deep { by } => format!("d{by}"),
            }
        );
    }
}
