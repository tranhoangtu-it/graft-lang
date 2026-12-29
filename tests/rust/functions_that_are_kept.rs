use std::collections::HashMap;
fn make_adder(n: i32) -> impl Fn(i32) -> i32 { move |x| x + n }
fn make_greeter(greeting: &str) -> Box<dyn Fn(&str) -> String + '_> { Box::new(move |name| format!("{}, {}!", greeting, name)) }
fn counter() -> impl FnMut() -> u32 { let mut c = 0; move || { c += 1; c } }
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C { move |x| g(f(x)) }
fn twice<F: Fn(i32) -> i32>(f: F) -> impl Fn(i32) -> i32 { move |x| f(f(x)) }
struct Bus { handlers: Vec<(String, Box<dyn Fn(i32) -> i32>)>, log: Vec<String> }
impl Bus {
    fn on(&mut self, name: &str, f: impl Fn(i32) -> i32 + 'static) -> &mut Self { self.handlers.push((name.to_string(), Box::new(f))); self }
    fn fire(&mut self, x: i32) { for (n, h) in &self.handlers { let r = h(x); self.log.push(format!("{}={}", n, r)); } }
}
struct Lazy<T, F: Fn() -> T> { make: F, value: Option<T> }
impl<T: Clone, F: Fn() -> T> Lazy<T, F> {
    fn new(make: F) -> Self { Lazy { make, value: None } }
    fn get(&mut self) -> T { if self.value.is_none() { self.value = Some((self.make)()); } self.value.clone().unwrap() }
}
fn pipeline(steps: Vec<Box<dyn Fn(f64) -> f64>>) -> impl Fn(f64) -> f64 { move |x| steps.iter().fold(x, |acc, s| s(acc)) }
fn main() {
    let add5 = make_adder(5);
    let add9 = make_adder(9);
    println!("{} {} {}", add5(1), add9(1), add5(2));
    println!("{}", make_greeter("Hi")("Bo"));
    let mut a = counter(); let mut b = counter();
    println!("{} {} {} {}", a(), a(), b(), a());
    let h = compose(|x: i32| x * 2, |y: i32| format!("<{}>", y));
    println!("{} {}", h(21), h(1));
    println!("{}", twice(twice(make_adder(3)))(10));
    let mut bus = Bus { handlers: vec![], log: vec![] };
    let k = 7; let table = vec![1, 2, 3];
    bus.on("mul", move |x| x * k).on("sum", move |x| table.iter().sum::<i32>() + x).on("neg", |x| -x);
    bus.fire(2); bus.fire(3);
    println!("{:?}", bus.log);
    let name = String::from("Ann");
    let mut lazy = Lazy::new(move || name.len() * 2);
    println!("{} {}", lazy.get(), lazy.get());
    let factor = 1.5;
    let p = pipeline(vec![Box::new(move |x| x * factor), Box::new(|x| x + 1.0), Box::new(f64::sqrt)]);
    println!("{:.4} {:.4}", p(2.0), p(10.0));
    let mut ops: HashMap<&str, Box<dyn Fn(i32, i32) -> i32>> = HashMap::new();
    let bias = 100;
    ops.insert("add", Box::new(|a, b| a + b)); ops.insert("biased", Box::new(move |a, b| a * b + bias));
    println!("{} {}", ops["add"](2, 3), ops.get("biased").map(|f| f(2, 3)).unwrap_or(0));
    let adders: Vec<_> = (1..=3).map(|n| make_adder(n)).collect();
    println!("{:?}", adders.iter().map(|f| f(10)).collect::<Vec<_>>());
    let fs: Vec<Box<dyn Fn() -> String>> = (0..3).map(|i| Box::new(move || format!("#{}", i)) as Box<dyn Fn() -> String>).collect();
    for f in &fs { print!("{} ", f()); }
    println!();
}
