use std::fmt::{Debug, Display};
use std::collections::HashMap;

trait Describe { fn describe(&self) -> String; fn twice(&self) -> String { format!("{}{}", self.describe(), self.describe()) } }
impl Describe for i32 { fn describe(&self) -> String { format!("int {}", self) } }
impl Describe for f64 { fn describe(&self) -> String { format!("float {:.1}", self) } }
impl Describe for bool { fn describe(&self) -> String { if *self { "yes".to_string() } else { "no".to_string() } } }
impl Describe for String { fn describe(&self) -> String { format!("text '{}' of {}", self, self.len()) } }
impl Describe for char { fn describe(&self) -> String { format!("char {}", self) } }
impl<T: Describe> Describe for Vec<T> {
    fn describe(&self) -> String { format!("[{}]", self.iter().map(|x| x.describe()).collect::<Vec<_>>().join(", ")) }
}
impl<T: Describe> Describe for Option<T> {
    fn describe(&self) -> String { match self { Some(x) => format!("some {}", x.describe()), None => "nothing".into() } }
}
struct Pt { x: i32, y: i32 }
impl Describe for Pt { fn describe(&self) -> String { format!("({}, {})", self.x, self.y) } }
struct Pair<A, B> { a: A, b: B }
impl<B: Describe, A: Describe> Describe for Pair<A, B> { fn describe(&self) -> String { format!("<{} & {}>", self.a.describe(), self.b.describe()) } }

trait Loud { fn loud(&self) -> String; }
impl<T: Display> Loud for T { fn loud(&self) -> String { self.to_string().to_uppercase() + "!" } }

trait Zero { fn zero() -> Self; fn is_zero(&self) -> bool; const NAME: &'static str; }
impl Zero for i32 { fn zero() -> Self { 0 } fn is_zero(&self) -> bool { *self == 0 } const NAME: &'static str = "i32"; }
impl Zero for f64 { fn zero() -> f64 { 0.0 } fn is_zero(&self) -> bool { *self == 0.0 } const NAME: &'static str = "f64"; }
fn first_or_zero<T: Zero + Copy>(v: &[T]) -> T { if v.is_empty() { T::zero() } else { v[0] } }
fn count_zeros<T>(v: &[T]) -> usize where T: Zero { v.iter().filter(|x| x.is_zero()).count() }

trait Stats { fn mean(&self) -> f64; fn biggest(&self) -> Option<f64>; }
impl Stats for Vec<f64> {
    fn mean(&self) -> f64 { if self.is_empty() { 0.0 } else { self.iter().sum::<f64>() / self.len() as f64 } }
    fn biggest(&self) -> Option<f64> { self.iter().cloned().fold(None, |m, x| match m { None => Some(x), Some(y) => Some(if x > y { x } else { y }) }) }
}

fn all(items: &[Box<dyn Describe>]) -> Vec<String> { items.iter().map(|d| d.describe()).collect() }
fn show(d: &dyn Describe) { println!("{}", d.twice()); }
fn show_debug<T: Describe + Debug>(t: T) { println!("{:?} {}", t, t.describe()); }

struct Stack<T> { items: Vec<T> }
impl<T: Describe + Clone> Stack<T> {
    fn new() -> Self { Stack { items: Vec::new() } }
    fn push(&mut self, t: T) { self.items.push(t); }
    fn top(&self) -> Option<T> { self.items.last().cloned() }
    fn all(&self) -> String { self.items.iter().map(|i| i.describe()).collect::<Vec<String>>().join("/") }
}

fn main() {
    let items: Vec<Box<dyn Describe>> = vec![
        Box::new(5), Box::new(2.5), Box::new(true), Box::new(String::from("hey")), Box::new('c'),
        Box::new(vec![1, 2, 3]), Box::new(Some(4)), Box::new(Pt { x: 1, y: -2 }),
        Box::new(Pair { a: 1, b: vec!["x".to_string(), "yz".to_string()] }), Box::new({ let n: Option<i32> = None; n }),
    ];
    for s in all(&items) { println!("{}", s); }
    show(&7); show(&Pt { x: 3, y: 4 }); show(&"abc".to_string()); show(&vec![true, false]);
    println!("{} {}", 5.describe(), "x".to_string().describe());
    println!("{} {}", "quiet".loud(), 42.loud());
    show_debug(3); show_debug(vec![1.5, 2.0]);
    let none: f64 = first_or_zero(&[]);
    println!("{} {:.1} {}", first_or_zero(&[7, 8]), none, count_zeros(&[0, 1, 0]));
    let v = vec![1.0, 4.0, 2.5];
    println!("{} {:?}", v.mean(), v.biggest());
    let mut st: Stack<i32> = Stack::new();
    st.push(1); st.push(2);
    println!("{} {:?}", st.all(), st.top());
    let mut map: HashMap<&str, Box<dyn Describe>> = HashMap::new();
    map.insert("a", Box::new(1)); map.insert("b", Box::new("t".to_string()));
    let mut keys: Vec<_> = map.keys().copied().collect(); keys.sort();
    for k in keys { println!("{} = {}", k, map[k].describe()); }
    println!("{}", <i32 as Describe>::describe(&9));
    println!("{}", Describe::describe(&Pt { x: 0, y: 0 }));
}


