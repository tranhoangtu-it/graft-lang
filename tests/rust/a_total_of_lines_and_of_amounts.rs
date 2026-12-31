use std::iter::{Product, Sum};
use std::ops::{Add, Mul};
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cents(i64);
#[derive(Debug, Clone)]
struct Line {
    price: Cents,
    n: i64,
}
impl Add for Cents {
    type Output = Cents;
    fn add(self, o: Cents) -> Cents {
        Cents(self.0 + o.0)
    }
}
impl Mul<i64> for Cents {
    type Output = Cents;
    fn mul(self, o: i64) -> Cents {
        Cents(self.0 * o)
    }
}
impl Sum for Cents {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Cents(0), |a, b| a + b)
    }
}
impl<'a> Sum<&'a Cents> for Cents {
    fn sum<I: Iterator<Item = &'a Cents>>(iter: I) -> Self {
        iter.fold(Cents(0), |acc, x| acc + *x)
    }
}
impl<'a> Sum<&'a Line> for Cents {
    fn sum<I: Iterator<Item = &'a Line>>(iter: I) -> Self {
        iter.map(|l| l.price * l.n).sum()
    }
}
impl Product for Cents {
    fn product<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Cents(1), |a, b| Cents(a.0 * b.0))
    }
}
fn main() {
    let lines = vec![
        Line {
            price: Cents(150),
            n: 2,
        },
        Line {
            price: Cents(99),
            n: 3,
        },
    ];
    let total: Cents = lines.iter().sum();
    println!("{:?}", total);
    println!("{:?}", lines.iter().map(|l| l.price).sum::<Cents>());
    println!("{:?}", lines.iter().sum::<Cents>());
    let all = [Cents(2), Cents(3)];
    println!(
        "{:?} {:?}",
        all.iter().sum::<Cents>(),
        all.into_iter().product::<Cents>()
    );
    let empty: Cents = Vec::<Cents>::new().iter().sum();
    println!("{:?}", empty);
}
