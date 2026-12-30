use std::collections::HashMap; use std::rc::Rc; use std::cell::{Cell, RefCell};
struct Counter { hits: Cell<u32> }
struct Memo<F: Fn(u64) -> u64> { f: F, seen: RefCell<HashMap<u64, u64>>, stats: Rc<Counter> }
impl<F: Fn(u64) -> u64> Memo<F> { fn new(f: F, stats: Rc<Counter>) -> Self { Memo { f, seen: RefCell::new(HashMap::new()), stats } } fn get(&self, n: u64) -> u64 { if let Some(v) = self.seen.borrow().get(&n) { self.stats.hits.set(self.stats.hits.get() + 1); return *v; } let v = (self.f)(n); self.seen.borrow_mut().insert(n, v); v } }
struct Pipeline<T> { steps: Vec<(String, Box<dyn Fn(T) -> T>)> }
impl<T: Clone + std::fmt::Debug + 'static> Pipeline<T> { fn new() -> Self { Pipeline { steps: Vec::new() } } fn step(mut self, name: &str, f: impl Fn(T) -> T + 'static) -> Self { self.steps.push((name.to_string(), Box::new(f))); self } fn run(&self, x: T) -> (T, Vec<String>) { let mut trace = vec![]; let mut cur = x; for (name, f) in &self.steps { let before = cur.clone(); cur = f(cur); trace.push(format!("{name}: {before:?} -> {cur:?}")); } (cur, trace) } }
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C { move |x| g(f(x)) }
fn make_adder(n: i32) -> Box<dyn Fn(i32) -> i32> { Box::new(move |x| x + n) }
fn apply_n(f: &dyn Fn(i32) -> i32, n: usize, x: i32) -> i32 { (0..n).fold(x, |a, _| f(a)) }
fn main() {
    let stats = Rc::new(Counter { hits: Cell::new(0) });
    let m = Memo::new(|n| (1..=n).product(), stats.clone()); println!("{} {} {} hits {}", m.get(5), m.get(5), m.get(10), stats.hits.get());
    let p = Pipeline::new().step("double", |x: i32| x * 2).step("inc", |x| x + 1); let (r, t) = p.run(5); println!("{r} {t:?}");
    let q: Pipeline<String> = Pipeline::new().step("trim", |s: String| s.trim().to_string()).step("up", |s| s.to_uppercase()); println!("{:?}", q.run("  hey ".to_string()));
    let h = compose(|x: i32| x + 1, |y: i32| format!("<{y}>")); println!("{}", h(4)); let add = make_adder(10); println!("{} {}", add(1), apply_n(&*add, 3, 0));
    let mut fs: Vec<(&str, fn(f64) -> f64)> = vec![("sqrt", f64::sqrt), ("abs", f64::abs)]; fs.push(("half", |x| x / 2.0)); for (n, f) in &fs { println!("{n} {}", f(16.0)); }
    let mut count = 0; let mut tick = || { count += 1; count }; tick(); tick(); println!("{count}");
}