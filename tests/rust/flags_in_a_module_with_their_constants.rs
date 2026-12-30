#![allow(dead_code)]
mod perms {
    use std::fmt;
    use std::ops::{BitAnd, BitOr, Not};

    #[derive(Clone, Copy, PartialEq, Eq, Default)]
    pub struct Perms(u8);

    impl Perms {
        pub const READ: Perms = Perms(1);
        pub const WRITE: Perms = Perms(1 << 1);
        pub const EXEC: Perms = Perms(1 << 2);
        pub const ALL: Perms = Perms(0b111);

        pub const fn bits(self) -> u8 {
            self.0
        }
        pub fn contains(self, other: Perms) -> bool {
            self & other == other
        }
    }

    impl BitOr for Perms {
        type Output = Perms;
        fn bitor(self, r: Perms) -> Perms {
            Perms(self.0 | r.0)
        }
    }
    impl BitAnd for Perms {
        type Output = Perms;
        fn bitand(self, r: Perms) -> Perms {
            Perms(self.0 & r.0)
        }
    }
    impl Not for Perms {
        type Output = Perms;
        fn not(self) -> Perms {
            Perms(!self.0 & Perms::ALL.0)
        }
    }

    impl fmt::Debug for Perms {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let names = [(Perms::READ, 'r'), (Perms::WRITE, 'w'), (Perms::EXEC, 'x')];
            for (p, c) in names {
                write!(f, "{}", if self.contains(p) { c } else { '-' })?;
            }
            Ok(())
        }
    }
}
mod files {
    use crate::perms::Perms;
    #[derive(Debug)]
    pub struct File<'a> {
        pub name: &'a str,
        pub perms: Perms,
    }
    pub fn readable<'a>(files: &'a [File<'a>]) -> Vec<&'a str> {
        files
            .iter()
            .filter(|f| f.perms.contains(Perms::READ))
            .map(|f| f.name)
            .collect()
    }
}
use perms::Perms;
fn main() {
    let rw = Perms::READ | Perms::WRITE;
    println!("{:?} {:?} {:?} {}", rw, !rw, Perms::default(), rw.bits());
    let files = [
        files::File {
            name: "a",
            perms: rw,
        },
        files::File {
            name: "b",
            perms: Perms::EXEC,
        },
    ];
    println!("{:?}", files::readable(&files));
    println!("{:?}", files[1]);
}
