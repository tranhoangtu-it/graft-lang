use std::fmt;
use std::ops::{Deref, DerefMut};
struct Id(u32);
impl Deref for Id {
    type Target = u32;
    fn deref(&self) -> &u32 {
        &self.0
    }
}
impl DerefMut for Id {
    fn deref_mut(&mut self) -> &mut u32 {
        &mut self.0
    }
}
impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}
struct Both<'a>(&'a Id, Id);
struct Named<'a> {
    pub id: &'a Id,
    pub(crate) other: Id,
    n: u8,
}
fn main() {
    let a = Id(4);
    let b = Both(&a, Id(5));
    println!("{} {} {}", *b.0, **b.0, *b.1);
    let mut c = Named {
        id: &a,
        other: Id(6),
        n: 1,
    };
    *c.other += 10;
    println!("{} {} {} {}", *c.id, **c.id + 1, *c.other, c.n);
    println!("{}", c.id.pow(2) + c.other.count_ones());
}
