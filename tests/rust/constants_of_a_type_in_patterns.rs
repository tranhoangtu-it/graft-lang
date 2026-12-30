// Compare with rustc: constants of a type in patterns.
#![allow(unused)]
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
struct Gf { v: u8 }
impl Gf { const ZERO: Gf = Gf { v: 0 }; const ONE: Self = Self { v: 1 };
    fn div(a: Gf, b: Gf) -> Option<Gf> { match (a, b) { (_, Self::ZERO) => None, (Gf::ZERO, _) => Some(Gf::ZERO), (x, Gf::ONE) => Some(x), (x, y) => Some(Gf { v: x.v / y.v }) } } }
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Level { Low, High(u8) }
impl Level { const DEFAULT: Level = Level::High(3); const TOP: u8 = 9; }
const NAME: &str = "bob";
const START: char = '<';
fn l(x: Level) -> &'static str { match x { Level::DEFAULT => "default", Level::High(Level::TOP) => "top", Level::High(_) => "high", Level::Low => "low" } }
fn main() {
    println!("{:?} {:?} {:?} {:?}", Gf::div(Gf { v: 6 }, Gf::ZERO), Gf::div(Gf::ZERO, Gf { v: 2 }), Gf::div(Gf { v: 7 }, Gf::ONE), Gf::div(Gf { v: 6 }, Gf { v: 2 }));
    for x in [Level::Low, Level::High(3), Level::High(9), Level::High(4)] { println!("{}", l(x)); }
    for n in ["bob", "al"] { match n { NAME => println!("it is bob"), other => println!("{other}") } }
    match Some(Gf::ONE) { Some(Gf::ZERO) => println!("0"), Some(Gf::ONE) => println!("1"), _ => println!("?") }
    match "<a".chars().next() { Some(START) => println!("start"), _ => println!("no") }
    if let Gf::ZERO = (Gf { v: 0 }) { println!("zero"); }
    println!("{}", matches!(Gf { v: 1 }, Gf::ZERO | Gf::ONE));
    println!("{}", [1u8, 9, 3].iter().filter(|x| matches!(**x, Level::TOP)).count());
    let v = [Gf::ZERO, Gf::ONE]; if let [Gf::ZERO, x] = v { println!("{x:?}"); }
}
