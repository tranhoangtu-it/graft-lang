use std::collections::BTreeMap;
use std::iter::{self, Sum};
use std::ops::{Add, AddAssign, Mul, Sub};
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
struct Kg(f64);
impl Add for Kg {
    type Output = Kg;
    fn add(self, o: Kg) -> Kg {
        Kg(self.0 + o.0)
    }
}
impl<'a> Add<&'a Kg> for Kg {
    type Output = Kg;
    fn add(self, o: &'a Kg) -> Kg {
        self + *o
    }
}
impl Sub for Kg {
    type Output = Kg;
    fn sub(self, o: Kg) -> Kg {
        Kg(self.0 - o.0)
    }
}
impl Mul<f64> for Kg {
    type Output = Kg;
    fn mul(self, k: f64) -> Kg {
        Kg(self.0 * k)
    }
}
impl Mul<Kg> for f64 {
    type Output = Kg;
    fn mul(self, k: Kg) -> Kg {
        k * self
    }
}
impl AddAssign for Kg {
    fn add_assign(&mut self, o: Kg) {
        *self = *self + o;
    }
}
impl Sum for Kg {
    fn sum<I: Iterator<Item = Kg>>(iter: I) -> Kg {
        iter.fold(Kg::default(), Add::add)
    }
}
impl<'a> Sum<&'a Kg> for Kg {
    fn sum<I: Iterator<Item = &'a Kg>>(iter: I) -> Kg {
        iter.fold(Kg::default(), Add::add)
    }
}
fn mean(xs: &[Kg]) -> Option<Kg> {
    if xs.is_empty() {
        None
    } else {
        Some(xs.iter().sum::<Kg>() * (1.0 / xs.len() as f64))
    }
}
fn main() {
    let xs = vec![Kg(1.0), Kg(2.5), Kg(4.0)];
    println!("{:?} {:?}", mean(&xs), mean(&[]));
    let by: BTreeMap<bool, Vec<Kg>> = xs.iter().fold(BTreeMap::new(), |mut m, k| {
        m.entry(k.0 > 2.0).or_insert_with(Vec::new).push(*k);
        m
    });
    for (big, ks) in &by {
        println!("{} {:?}", big, ks.iter().copied().sum::<Kg>());
    }
    let total: Kg = by.values().flatten().sum();
    println!("{:?}", total);
    println!("{:?}", iter::repeat(Kg(0.5)).take(4).sum::<Kg>());
    println!("{:?} {:?}", 2.0 * xs[1], Mul::mul(xs[2], 0.5));
    let mut t = Kg(1.0);
    for k in &xs {
        t += *k;
    }
    println!("{:?}", t);
    println!(
        "{:?}",
        xs.iter().map(|k| k.0).map(f64::sqrt).fold(0.0, f64::max)
    );
    println!(
        "{:?}",
        xs.iter().copied().reduce(|a, b| if a > b { a } else { b })
    );
    let f: fn(Kg, Kg) -> Kg = Add::add;
    println!("{:?}", f(xs[0], xs[1]));
}
