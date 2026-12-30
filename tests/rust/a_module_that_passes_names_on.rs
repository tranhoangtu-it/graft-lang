mod outer {
    mod hidden {
        pub struct Thing {
            pub v: u32,
        }
        impl Thing {
            pub fn new(v: u32) -> Self {
                Self { v }
            }
        }
        pub fn make() -> Thing {
            Thing::new(9)
        }
    }
    pub use self::hidden::Thing;
    pub use hidden::make as build;
    pub fn both() -> u32 {
        build().v + Thing::new(1).v
    }
    pub mod prelude {
        pub use super::both;
        pub use super::Thing;
    }
}
use outer::prelude::*;
fn main() {
    let t = Thing::new(4);
    println!("{} {} {}", t.v, outer::build().v, both());
    let u: outer::Thing = outer::Thing { v: 5 };
    println!("{}", u.v);
}
