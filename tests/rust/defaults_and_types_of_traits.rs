use std::collections::HashMap;
use std::fmt::{self, Debug, Display};
trait Mixer {
    fn mix(&self, x: u64) -> u64;
}
#[derive(Default, Clone, Copy)]
struct Plain;
#[derive(Default, Clone, Copy)]
struct Salted {
    salt: u64,
}
impl Mixer for Plain {
    fn mix(&self, x: u64) -> u64 {
        x
    }
}
impl Mixer for Salted {
    fn mix(&self, x: u64) -> u64 {
        x ^ self.salt
    }
}
struct Table<V, M = Plain> {
    rows: Vec<(u64, V)>,
    mixer: M,
}
impl<V> Table<V> {
    fn new() -> Self {
        Table {
            rows: Vec::new(),
            mixer: Plain,
        }
    }
}
impl<V: Clone, M: Mixer> Table<V, M> {
    fn with(mixer: M) -> Self {
        Table {
            rows: Vec::new(),
            mixer,
        }
    }
    fn put(&mut self, k: u64, v: V) {
        let k = self.mixer.mix(k);
        self.rows.push((k, v));
    }
    fn get(&self, k: u64) -> Option<V> {
        let k = self.mixer.mix(k);
        self.rows.iter().find(|r| r.0 == k).map(|r| r.1.clone())
    }
}
#[derive(Debug)]
struct MyError(String);
impl Display for MyError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "my: {}", self.0)
    }
}
type Result<T, E = MyError> = std::result::Result<T, E>;
fn half(n: i32) -> Result<i32> {
    if n % 2 == 0 {
        Ok(n / 2)
    } else {
        Err(MyError(format!("odd {n}")))
    }
}
fn text(n: i32) -> Result<i32, String> {
    half(n).map_err(|e| e.to_string())
}
#[derive(Debug, Clone)]
enum Instr<L = usize> {
    Jump(L),
    Nop,
}
fn resolve(i: &Instr<String>, names: &HashMap<String, usize>) -> Instr {
    match i {
        Instr::Jump(l) => Instr::Jump(names[l]),
        Instr::Nop => Instr::Nop,
    }
}
trait Entity {
    type Id: Copy + Debug + PartialEq;
    fn id(&self) -> Self::Id;
}
struct User {
    id: u32,
}
struct Tag {
    name: char,
}
impl Entity for User {
    type Id = u32;
    fn id(&self) -> u32 {
        self.id
    }
}
impl Entity for Tag {
    type Id = char;
    fn id(&self) -> Self::Id {
        self.name
    }
}
#[derive(Debug)]
enum RepoError<I> {
    Missing(I),
    Twice(I),
}
type RepoResult<T, E> = std::result::Result<T, RepoError<<E as Entity>::Id>>;
struct Repo<E: Entity> {
    all: Vec<E>,
}
impl<E: Entity> Repo<E> {
    fn add(&mut self, e: E) -> RepoResult<usize, E> {
        if self.all.iter().any(|o| o.id() == e.id()) {
            return Err(RepoError::Twice(e.id()));
        }
        self.all.push(e);
        Ok(self.all.len())
    }
    fn find(&self, id: E::Id) -> RepoResult<&E, E> {
        self.all
            .iter()
            .find(|e| e.id() == id)
            .ok_or(RepoError::Missing(id))
    }
}
struct Pair<A, B = A> {
    a: A,
    b: B,
}
fn first_id<E: Entity>(all: &[E]) -> Option<<E as Entity>::Id> {
    all.first().map(|e| e.id())
}
fn main() {
    let mut t: Table<&str> = Table::new();
    t.put(3, "three");
    println!("{:?} {:?}", t.get(3), t.get(4));
    let mut s = Table::with(Salted { salt: 99 });
    s.put(3, 1.5);
    println!("{:?} {}", s.get(3), s.rows[0].0);
    println!("{:?} {:?}", half(4).unwrap(), text(5));
    let mut names = HashMap::new();
    names.insert("end".to_string(), 7);
    println!(
        "{:?} {:?}",
        resolve(&Instr::Jump("end".to_string()), &names),
        resolve(&Instr::Nop, &names)
    );
    let mut r = Repo { all: vec![] };
    println!(
        "{:?} {:?} {:?}",
        r.add(User { id: 4 }),
        r.add(User { id: 4 }),
        r.find(9).map(|u| u.id)
    );
    let mut tags = Repo {
        all: vec![Tag { name: 'x' }],
    };
    println!(
        "{:?} {}",
        tags.add(Tag { name: 'x' }),
        tags.find('x').is_ok()
    );
    let p: Pair<i32> = Pair { a: 1, b: 2 };
    let q: Pair<i32, char> = Pair { a: 1, b: 'c' };
    println!("{} {}", p.a + p.b, q.b);
    println!("{:?}", first_id(&r.all));
}
