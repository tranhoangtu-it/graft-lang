use std::fmt;
use std::marker::PhantomData;
use std::ops::Add;
trait Currency {
    const SYMBOL: &'static str;
    const DIGITS: usize;
    fn name() -> &'static str;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Usd;
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Eur;
impl Currency for Usd {
    const SYMBOL: &'static str = "$";
    const DIGITS: usize = 2;
    fn name() -> &'static str {
        "dollar"
    }
}
impl Currency for Eur {
    const SYMBOL: &'static str = "E";
    const DIGITS: usize = 3;
    fn name() -> &'static str {
        "euro"
    }
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Money<C: Currency> {
    cents: i64,
    _c: PhantomData<C>,
}
impl<C: Currency> Money<C> {
    const ZERO: Money<C> = Money {
        cents: 0,
        _c: PhantomData,
    };
    fn new(cents: i64) -> Self {
        Money {
            cents,
            _c: PhantomData,
        }
    }
    fn text(&self) -> String {
        format!(
            "{}{}.{:0w$}",
            C::SYMBOL,
            self.cents / 100,
            self.cents % 100,
            w = C::DIGITS
        )
    }
}
impl<C: Currency> Add for Money<C> {
    type Output = Money<C>;
    fn add(self, o: Self) -> Self {
        Money::new(self.cents + o.cents)
    }
}
impl<C: Currency> fmt::Display for Money<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.text(), C::name())
    }
}
struct Id<T> {
    raw: u32,
    marker: std::marker::PhantomData<fn() -> T>,
}
impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Id<T> {}
struct Tagged<T>(u32, PhantomData<T>);
fn main() {
    let a: Money<Usd> = Money::new(150);
    let b = Money::<Usd>::new(275);
    println!("{}", a + b);
    println!("{}", Money::<Eur>::new(1005));
    println!("{}", a < b);
    println!("{}", (a + b).cents + Money::<Usd>::ZERO.cents);
    let id: Id<String> = Id {
        raw: 7,
        marker: PhantomData,
    };
    let other = id;
    println!("{} {}", id.raw, other.raw);
    let t: Tagged<f64> = Tagged(3, PhantomData);
    println!("{}", t.0);
    let p: PhantomData<i32> = PhantomData;
    println!("{}", p == PhantomData);
    let list: Vec<Money<Eur>> = (1..4).map(Money::new).collect();
    println!(
        "{}",
        list.iter()
            .map(|m| m.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
}
