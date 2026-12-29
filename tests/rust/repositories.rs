use std::collections::HashMap;
use std::fmt::Debug;
trait Animal { fn name(&self) -> String; fn noise(&self) -> &'static str { "..." } fn speak(&self) -> String { format!("{} says {}", self.name(), self.noise()) } }
#[derive(Clone)] struct Dog { name: String }
struct Cat;
impl Animal for Dog { fn name(&self) -> String { self.name.clone() } fn noise(&self) -> &'static str { "woof" } }
impl Animal for Cat { fn name(&self) -> String { String::from("Cat") } }
trait Repository<T> { fn save(&mut self, id: u32, t: T) -> Option<T>; fn find(&self, id: u32) -> Option<&T>; fn count(&self) -> usize; }
struct MemRepo<T> { data: HashMap<u32, T> }
impl<T> MemRepo<T> { fn new() -> Self { MemRepo { data: HashMap::new() } } }
impl<T: Clone + Debug> Repository<T> for MemRepo<T> {
    fn save(&mut self, id: u32, t: T) -> Option<T> { self.data.insert(id, t) }
    fn find(&self, id: u32) -> Option<&T> { self.data.get(&id) }
    fn count(&self) -> usize { self.data.len() }
}
struct Service<R: Repository<String>> { repo: R }
impl<R: Repository<String>> Service<R> {
    fn register(&mut self, id: u32, name: &str) -> Result<(), String> {
        if self.repo.find(id).is_some() { return Err(format!("id {} taken", id)); }
        self.repo.save(id, name.to_string());
        Ok(())
    }
}
trait Stack2 { type Item; fn put(&mut self, x: Self::Item); fn top(&self) -> Option<&Self::Item>; }
impl<T> Stack2 for Vec<T> { type Item = T; fn put(&mut self, x: T) { self.push(x); } fn top(&self) -> Option<&T> { self.last() } }
fn loudest(zoo: &[Box<dyn Animal>]) -> Option<&Box<dyn Animal>> { zoo.iter().max_by_key(|a| a.noise().len()) }
fn print_all<T>(items: &[T]) where T: Animal { for i in items { println!("{}", i.speak()); } }
fn main() {
    let zoo: Vec<Box<dyn Animal>> = vec![Box::new(Dog { name: "Rex".into() }), Box::new(Cat)];
    for a in zoo.iter() { println!("{}", a.speak()); }
    println!("{}", loudest(&zoo).map(|a| a.name()).unwrap_or_default());
    print_all(&[Dog { name: "A".into() }, Dog { name: "B".into() }]);
    let mut s = Service { repo: MemRepo::new() };
    println!("{:?} {:?}", s.register(1, "ann"), s.register(1, "bob"));
    println!("{:?} {}", s.repo.find(1), s.repo.count());
    let mut st: Vec<i32> = Vec::new();
    st.put(3); st.put(4);
    println!("{:?}", st.top());
}
