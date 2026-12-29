fn make_adder(n: i32) -> impl Fn(i32) -> i32 { move |x| x + n }
fn make_op(name: &str) -> Option<Box<dyn Fn(f64, f64) -> f64>> {
    match name {
        "add" => Some(Box::new(|a, b| a + b)),
        "mul" => Some(Box::new(|a, b| a * b)),
        "pow" => Some(Box::new(f64::powf)),
        _ => None,
    }
}
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C { move |x| g(f(x)) }
fn apply_n<F>(n: usize, mut f: F) where F: FnMut(usize) { for i in 0..n { f(i); } }
fn apply_to_all(v: &mut Vec<i32>, f: &dyn Fn(i32) -> i32) { for x in v.iter_mut() { *x = f(*x); } }
struct Button { label: String, on_click: Box<dyn Fn(&str) -> String> }
struct Counter<F: Fn(u32) -> u32> { f: F, calls: u32 }
impl<F: Fn(u32) -> u32> Counter<F> {
    fn new(f: F) -> Self { Counter { f, calls: 0 } }
    fn call(&mut self, x: u32) -> u32 { self.calls += 1; (self.f)(x) }
}
fn main() {
    let add5 = make_adder(5);
    println!("{}", add5(1));
    for name in ["add", "mul", "pow", "nope"] {
        match make_op(name) { Some(f) => println!("{} {}", name, f(2.0, 5.0)), None => println!("no {}", name) }
    }
    let h = compose(|x: i32| x * 2, |y| format!("<{}>", y));
    println!("{}", h(21));
    let mut sum = 0;
    apply_n(5, |i| sum += i);
    println!("{}", sum);
    let mut v = vec![1, 2, 3];
    let offset = 10;
    apply_to_all(&mut v, &|x| x + offset);
    println!("{:?}", v);
    let b = Button { label: "ok".to_string(), on_click: Box::new(|who| format!("clicked by {}", who)) };
    println!("{}: {}", b.label, (b.on_click)("me"));
    let mut c = Counter::new(|x| x + 1);
    println!("{} {} {}", c.call(1), c.call(2), c.calls);
    let fs: Vec<(&str, fn(f64) -> f64)> = vec![("sin", f64::sin), ("sqrt", f64::sqrt), ("dbl", |x| x * 2.0)];
    for (n, f) in &fs { println!("{} {:.3}", n, f(1.0)); }
    let handlers: Vec<Box<dyn Fn(i32) -> i32>> = vec![Box::new(|x| x + 1), Box::new(move |x| x * offset)];
    println!("{}", handlers.iter().fold(1, |acc, f| f(acc)));
}
