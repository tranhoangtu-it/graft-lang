use std::iter::{Product, Sum};
use std::ops::{Add, Mul, MulAssign, Rem, Sub, SubAssign};
#[derive(Debug, Clone, PartialEq)]
struct Poly {
    c: Vec<i64>,
}
impl Add for Poly {
    type Output = Poly;
    fn add(self, o: Poly) -> Poly {
        let mut c = self.c;
        for (i, x) in o.c.into_iter().enumerate() {
            if i < c.len() {
                c[i] += x;
            } else {
                c.push(x);
            }
        }
        Poly { c }
    }
}
impl<'a> Mul<&'a Poly> for &'a Poly {
    type Output = Poly;
    fn mul(self, o: &Poly) -> Poly {
        let mut c = vec![0; self.c.len() + o.c.len() - 1];
        for (i, a) in self.c.iter().enumerate() {
            for (j, b) in o.c.iter().enumerate() {
                c[i + j] += a * b;
            }
        }
        Poly { c }
    }
}
impl Mul for Poly {
    type Output = Poly;
    fn mul(self, o: Poly) -> Poly {
        &self * &o
    }
}
impl Sum for Poly {
    fn sum<I: Iterator<Item = Poly>>(iter: I) -> Poly {
        iter.fold(Poly { c: vec![0] }, |a, b| a + b)
    }
}
trait Zero {
    fn zero() -> Self;
    fn is_zero(&self) -> bool;
}
trait One {
    fn one() -> Self;
}
impl Zero for Poly {
    fn zero() -> Self {
        Poly { c: vec![0] }
    }
    fn is_zero(&self) -> bool {
        self.c.iter().all(|x| *x == 0)
    }
}
impl One for Poly {
    fn one() -> Self {
        Poly { c: vec![1] }
    }
}
impl Zero for i64 {
    fn zero() -> Self {
        0
    }
    fn is_zero(&self) -> bool {
        *self == 0
    }
}
impl One for i64 {
    fn one() -> Self {
        1
    }
}
fn power<T: One + Clone + Mul<Output = T>>(base: T, mut n: u32) -> T {
    let mut r = T::one();
    let mut b = base;
    while n > 0 {
        if n & 1 == 1 {
            r = r * b.clone();
        }
        b = b.clone() * b;
        n >>= 1;
    }
    r
}
fn matmul<T: Zero + Copy + Add<Output = T> + Mul<Output = T>>(
    a: &[Vec<T>],
    b: &[Vec<T>],
) -> Vec<Vec<T>> {
    let n = b[0].len();
    a.iter()
        .map(|row| {
            (0..n)
                .map(|j| row.iter().zip(b).fold(T::zero(), |s, (x, r)| s + *x * r[j]))
                .collect()
        })
        .collect()
}
fn gcd<T: Copy + PartialEq + Zero + Rem<Output = T>>(a: T, b: T) -> T {
    if b.is_zero() {
        a
    } else {
        gcd(b, a % b)
    }
}
fn sum_all<T: Sum>(v: Vec<T>) -> T {
    v.into_iter().sum()
}
fn horner<T>(c: &[T], x: &T) -> T
where
    T: Zero + Clone + Add<Output = T> + Mul<Output = T>,
{
    c.iter()
        .rev()
        .fold(T::zero(), |acc, k| acc * x.clone() + k.clone())
}
struct Acc<T> {
    total: T,
    steps: usize,
}
impl<T: Copy + Add<Output = T> + SubAssign + MulAssign> Acc<T> {
    fn feed(&mut self, x: T) -> &mut Self {
        self.total = self.total + x;
        self.steps += 1;
        self
    }
    fn scale(&mut self, k: T, off: T) {
        self.total *= k;
        self.total -= off;
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mod7(u32);
impl Add for Mod7 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Mod7((self.0 + o.0) % 7)
    }
}
impl Sub for Mod7 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Mod7((self.0 + 7 - o.0) % 7)
    }
}
impl Mul for Mod7 {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Mod7(self.0 * o.0 % 7)
    }
}
impl SubAssign for Mod7 {
    fn sub_assign(&mut self, o: Self) {
        *self = *self - o;
    }
}
impl MulAssign for Mod7 {
    fn mul_assign(&mut self, o: Self) {
        *self = *self * o;
    }
}
impl Product for Mod7 {
    fn product<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Mod7(1), |a, b| a * b)
    }
}
impl Zero for Mod7 {
    fn zero() -> Self {
        Mod7(0)
    }
    fn is_zero(&self) -> bool {
        self.0 == 0
    }
}
fn prod<T: Product + Copy>(v: &[T]) -> T {
    v.iter().copied().product()
}
fn main() {
    let p = Poly { c: vec![1, 1] };
    println!("{:?} {}", power(p.clone(), 5), power(3i64, 9));
    println!(
        "{:?} {:?}",
        matmul(&[vec![1, 2], vec![3, 4]], &[vec![5, 6], vec![7, 8]]),
        matmul(&[vec![Mod7(3), Mod7(6)]], &[vec![Mod7(4)], vec![Mod7(5)]])
    );
    println!("{}", gcd(84i64, 36));
    println!(
        "{:?} {}",
        sum_all(vec![p.clone(), Poly { c: vec![4, 5, 6] }]),
        sum_all(vec![1.5, 2.5])
    );
    println!(
        "{:?} {}",
        horner(&[p.clone(), Poly { c: vec![0, 2] }], &p),
        horner(&[1i64, 2, 3], &10)
    );
    let mut a = Acc {
        total: 1.5,
        steps: 0,
    };
    a.feed(2.0).feed(0.5);
    a.scale(2.0, 1.0);
    println!("{} {}", a.total, a.steps);
    let mut m = Acc {
        total: Mod7(3),
        steps: 0,
    };
    m.feed(Mod7(6));
    m.scale(Mod7(5), Mod7(1));
    println!("{:?} {}", m.total, m.steps);
    println!("{:?} {}", prod(&[Mod7(3), Mod7(5)]), prod(&[2, 3, 4]));
}
