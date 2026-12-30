mod a {
    pub fn base() -> i32 {
        1
    }
    pub mod b {
        pub fn base() -> i32 {
            2
        }
        pub mod c {
            pub fn go() -> i32 {
                super::base() * 10 + super::super::base() + crate::base() * 100 + self::own() * 1000
            }
            fn own() -> i32 {
                4
            }
            pub mod d {
                use super::super::super::*;
                pub fn go() -> i32 {
                    base()
                }
            }
        }
    }
}
fn base() -> i32 {
    3
}
fn main() {
    println!("{} {}", a::b::c::go(), a::b::c::d::go());
    println!("{}", self::base() + crate::a::base());
}
