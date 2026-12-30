use std::collections::{BTreeMap as Tree, HashSet as Set, LinkedList as List};
use std::fmt::{self, Display, Write as FmtWrite};
use std::io::Result as IoResult;
use std::rc::Rc as Shared;
struct P(i32);
impl Display for P { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "<{}>", self.0) } }
fn go() -> IoResult<i32> { Ok(3) }
fn main() {
    let mut l: List<i32> = List::new(); l.push_front(1); println!("{l:?}");
    let mut t: Tree<i32, Set<i32>> = Tree::new(); t.entry(1).or_insert_with(Set::new).insert(4); println!("{t:?}");
    let mut s = String::new(); write!(s, "{}", P(4)).unwrap(); println!("{s} {:?}", go().unwrap());
    let r = Shared::new(5); let q = Shared::clone(&r); println!("{}", *r + *q);
}
