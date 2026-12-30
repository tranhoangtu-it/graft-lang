use std::iter::{Product, Sum};
use std::ops::{
    Add, AddAssign, Div, Index, IndexMut, Mul, Neg, Not, Rem, Shl, Shr, Sub, SubAssign,
};
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
struct V2 {
    x: f64,
    y: f64,
}
impl V2 {
    const ZERO: V2 = V2 { x: 0.0, y: 0.0 };
    const fn new(x: f64, y: f64) -> Self {
        V2 { x, y }
    }
}
impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        V2::new(self.x + o.x, self.y + o.y)
    }
}
impl<'a> Add<&'a V2> for &'a V2 {
    type Output = V2;
    fn add(self, o: &V2) -> V2 {
        *self + *o
    }
}
impl Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        V2::new(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f64> for V2 {
    type Output = V2;
    fn mul(self, k: f64) -> V2 {
        V2::new(self.x * k, self.y * k)
    }
}
impl Mul<V2> for f64 {
    type Output = V2;
    fn mul(self, v: V2) -> V2 {
        v * self
    }
}
impl Mul<V2> for V2 {
    type Output = f64;
    fn mul(self, o: V2) -> f64 {
        self.x * o.x + self.y * o.y
    }
}
impl Div<f64> for V2 {
    type Output = V2;
    fn div(self, k: f64) -> V2 {
        V2::new(self.x / k, self.y / k)
    }
}
impl Neg for V2 {
    type Output = V2;
    fn neg(self) -> V2 {
        V2::new(-self.x, -self.y)
    }
}
impl AddAssign for V2 {
    fn add_assign(&mut self, o: V2) {
        self.x += o.x;
        self.y += o.y;
    }
}
impl SubAssign<f64> for V2 {
    fn sub_assign(&mut self, o: f64) {
        self.x -= o;
        self.y -= o;
    }
}
impl Sum for V2 {
    fn sum<I: Iterator<Item = V2>>(it: I) -> V2 {
        it.fold(V2::ZERO, Add::add)
    }
}
impl<'a> Sum<&'a V2> for V2 {
    fn sum<I: Iterator<Item = &'a V2>>(it: I) -> V2 {
        it.fold(V2::ZERO, |a, b| a + *b)
    }
}
fn main() {
    let a = V2::new(1.0, 2.0);
    let b = V2::new(0.5, -1.0);
    println!("{:?}", a + b);
    println!("{:?}", &a + &b);
    println!("{:?} {:?}", a * 2.0, 3.0 * b);
    println!("{}", a * b);
    println!("{:?}", -(a - b) / 2.0);
    let mut c = a;
    c += b;
    c -= 0.25;
    println!("{:?}", c);
    let all = vec![a, b, c];
    let s: V2 = all.iter().sum();
    println!("{:?}", s);
    println!("{:?}", all.iter().copied().sum::<V2>());
    println!("{:?}", all.into_iter().map(|v| v * 2.0).sum::<V2>());
    println!("{:?}", Add::add(a, b));
    println!("{:?}", Mul::<f64>::mul(a, 4.0));
}
