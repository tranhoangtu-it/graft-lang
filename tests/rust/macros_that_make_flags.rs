use std::ops::{BitAnd, BitOr};
macro_rules! bitflags {
    ($(#[$m:meta])* $vis:vis struct $name:ident: $t:ty { $(const $flag:ident = $value:expr;)* }) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq)]
        $vis struct $name { bits: $t }
        impl $name {
            $(const $flag: $name = $name { bits: $value };)*
            fn empty() -> Self { $name { bits: 0 } }
            fn contains(self, other: Self) -> bool { self.bits & other.bits == other.bits }
            fn insert(&mut self, other: Self) { self.bits |= other.bits; }
            fn remove(&mut self, other: Self) { self.bits &= !other.bits; }
            fn names(self) -> Vec<&'static str> {
                let mut names = Vec::new();
                $(if self.contains($name::$flag) { names.push(stringify!($flag)); })*
                names
            }
        }
        impl BitOr for $name { type Output = Self; fn bitor(self, rhs: Self) -> Self { $name { bits: self.bits | rhs.bits } } }
        impl BitAnd for $name { type Output = Self; fn bitand(self, rhs: Self) -> Self { $name { bits: self.bits & rhs.bits } } }
    };
}
bitflags! {
    /// What may be done.
    #[derive(Debug)]
    pub struct Perm: u32 {
        const READ = 0b001;
        const WRITE = 1 << 1;
        const EXEC = 4;
    }
}
fn main() {
    let mut p = Perm::READ | Perm::EXEC;
    println!("{:?} {}", p.names(), p.contains(Perm::WRITE));
    p.insert(Perm::WRITE); p.remove(Perm::READ);
    println!("{:?} {:?} {}", p.names(), p, (p & Perm::EXEC) == Perm::EXEC);
    println!("{}", Perm::empty().names().len());
}
