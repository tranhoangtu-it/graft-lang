use std::fmt;
struct Celsius(f64);
impl fmt::Display for Celsius {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)?;
        f.write_str("C")
    }
}
struct Opt<T>(Option<T>);
impl<T: fmt::Display> fmt::Display for Opt<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match &self.0 {
            Some(x) => x.fmt(f),
            None => f.pad("-"),
        }
    }
}
struct Wrapper<'a>(&'a dyn fmt::Display);
impl<'a> fmt::Display for Wrapper<'a> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.0.fmt(f)
    }
}
enum Shape {
    Sq(u32),
    No,
}
impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let s = match self {
            Shape::Sq(n) => format!("sq{n}"),
            Shape::No => {
                return "no".fmt(f);
            }
        };
        s.fmt(f)
    }
}
fn main() {
    println!(
        "[{:8.2}] [{:<8}] [{}]",
        Celsius(21.456),
        Celsius(3.0),
        Celsius(-0.5)
    );
    println!(
        "[{:>5}] [{:>5}] [{:<5}] [{:^5}]",
        Opt(Some(12)),
        Opt::<i32>(None),
        Opt(Some("ab")),
        Opt(Some('x'))
    );
    println!("[{}] [{}]", Wrapper(&5), Wrapper(&"t"));
    println!(
        "[{:>6}] [{:>6}] [{:-<6}]",
        Shape::Sq(4),
        Shape::No,
        Shape::Sq(10)
    );
    println!(
        "[{:05}] [{:+}] [{:#}] [{:e}]",
        Opt(Some(-7)),
        Opt(Some(7)),
        Opt(Some(7)),
        1500.0
    );
}
