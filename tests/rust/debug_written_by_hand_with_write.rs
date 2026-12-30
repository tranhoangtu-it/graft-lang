use std::fmt::{self, Debug, Display};
struct Id(u32);
impl Debug for Id { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "#{}", self.0) } }
struct Pt { x: i32, y: i32 }
impl fmt::Debug for Pt { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "Pt({}, {})", self.x, self.y) } }
impl fmt::Display for Pt { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "<{} {}>", self.x, self.y) } }
struct Many { ids: Vec<Id>, s: String }
impl Debug for Many { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
    writeln!(f, "Many {{")?;
    for (i, id) in self.ids.iter().enumerate() { writeln!(f, "  {i}: {:?}", id)?; }
    write!(f, "}} {:?}", self.s)
} }
#[derive(Debug)] enum E { A(Id), B { p: Pt }, C }
#[derive(Debug)] struct W { m: Many, e: Vec<E>, id: Id }
struct Same(i32);
impl Display for Same { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "s{}", self.0) } }
impl Debug for Same { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{}", self) } }
struct Same2(i32);
impl Display for Same2 { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "t{}", self.0) } }
impl Debug for Same2 { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { fmt::Display::fmt(self, f) } }
struct Secret(String);
impl Debug for Secret { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("Secret(***)") } }
struct Wrap<T>(T);
impl<T: Debug> Debug for Wrap<T> { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "Wrap<{:?}>", self.0) } }
struct Thru(Vec<i32>);
impl Debug for Thru { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { self.0.fmt(f) } }
struct Thru2(Vec<Id>);
impl Debug for Thru2 { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { fmt::Debug::fmt(&self.0, f) } }
fn main() {
    println!("{:?} {:#?}", Id(4), Id(4)); println!("{:?} {} {:#?}", Pt { x: 1, y: 2 }, Pt { x: 1, y: 2 }, vec![Pt { x: 1, y: 2 }]);
    let m = Many { ids: vec![Id(1), Id(2)], s: "a\"b".into() }; println!("{:?}", m); println!("{:#?}", m);
    let w = W { m, e: vec![E::A(Id(5)), E::B { p: Pt { x: 0, y: 1 } }, E::C], id: Id(9) }; println!("{:?}", w); println!("{:#?}", w);
    println!("{} {:?} {:#?} {:?}", Same(1), Same(1), Same(2), Some(Same2(3)));
    println!("{:?} {:#?}", Secret("x".into()), Some(Secret("y".into())));
    println!("{:?} {:?} {:#?}", Wrap(3), Wrap("a"), Wrap(vec![Wrap(1)]));
    println!("{:?} {:#?} {:?} {:#?}", Thru(vec![1, 2]), Thru(vec![1, 2]), Thru2(vec![Id(1)]), Thru2(vec![Id(1), Id(2)]));
    println!("{:?} {:?}", [Id(1), Id(2)], (Id(1), "x", Pt { x: 3, y: 4 }));
}
