#![allow(dead_code, unused_imports)]
//! The program.
/// A module.
#[allow(clippy::module_inception)]
pub mod tools {
    //! Inside of it.
    #![allow(unused)]
    use super::*;
    /// A function.
    #[inline]
    #[must_use]
    pub fn one() -> u8 {
        1
    }
    // behind
}
/* between */
mod empty {}
mod only_comment { /* nothing */
}
fn main() {
    println!("{}", tools::one());
}
