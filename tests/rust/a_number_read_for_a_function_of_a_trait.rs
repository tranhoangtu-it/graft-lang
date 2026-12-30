// A number that is read has a kind before a function of a trait is chosen for it.
trait Name {
    fn name(&self) -> String;
}

impl Name for i32 {
    fn name(&self) -> String {
        format!("i32:{self}")
    }
}

impl Name for i64 {
    fn name(&self) -> String {
        format!("i64:{self}")
    }
}

impl Name for u8 {
    fn name(&self) -> String {
        format!("u8:{self}")
    }
}

trait Double {
    fn double(&self) -> Self;
}

impl Double for u16 {
    fn double(&self) -> u16 {
        self * 2
    }
}

fn tell(t: &dyn Name) -> String {
    t.name()
}

fn tell_any<T: Name>(t: T) -> String {
    t.name()
}

fn main() {
    let far = "3000000000";
    let x = far.parse().unwrap_or(4);
    println!("{}", tell(&x));
    let y: i32 = x;
    println!("{y}");
    println!("{}", tell(&far.parse().unwrap_or(4)));
    println!("{}", far.parse().unwrap_or(4).name());
    println!("{} {}", 5.name(), (-5).name());
    println!("{} {}", tell_any(far.parse().unwrap_or(1)), tell_any("300".parse().unwrap_or(1u8)));
    let a = "300".parse().unwrap_or(5);
    let b: u8 = a;
    println!("{} {b}", tell_any(a));
    let c = far.parse().unwrap_or(6);
    let d: i64 = c;
    println!("{} {} {d}", c.name(), tell(&c));
    let all: Vec<Box<dyn Name>> = vec![Box::new(1), Box::new(2u8), Box::new(far.parse().unwrap_or(3))];
    println!("{:?}", all.iter().map(|x| x.name()).collect::<Vec<_>>());
    let boxed: Box<dyn Name> = Box::new("300".parse::<i64>().unwrap_or(7));
    println!("{}", boxed.name());
    println!("{}", "70000".parse().unwrap_or(4).double());
    let e = "70000".parse().unwrap_or(5);
    println!("{} {e}", e.double());
}
