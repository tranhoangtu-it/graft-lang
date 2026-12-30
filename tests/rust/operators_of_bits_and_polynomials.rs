use std::ops::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Bits(u8);
impl BitAnd for Bits {
    type Output = Self;
    fn bitand(self, o: Self) -> Self {
        Bits(self.0 & o.0)
    }
}
impl BitOr<u8> for Bits {
    type Output = Self;
    fn bitor(self, o: u8) -> Self {
        Bits(self.0 | o)
    }
}
impl BitOr for Bits {
    type Output = Self;
    fn bitor(self, o: Self) -> Self {
        Bits(self.0 | o.0)
    }
}
impl BitXorAssign for Bits {
    fn bitxor_assign(&mut self, o: Self) {
        self.0 ^= o.0;
    }
}
impl Not for Bits {
    type Output = Self;
    fn not(self) -> Self {
        Bits(!self.0)
    }
}
impl Shl<usize> for Bits {
    type Output = Self;
    fn shl(self, n: usize) -> Self {
        Bits(self.0 << n)
    }
}
impl Index<usize> for Bits {
    type Output = bool;
    fn index(&self, i: usize) -> &bool {
        if self.0 >> i & 1 == 1 {
            &true
        } else {
            &false
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
struct Poly(Vec<i64>);
impl<'a> Add<&'a Poly> for &'a Poly {
    type Output = Poly;
    fn add(self, o: &Poly) -> Poly {
        let n = self.0.len().max(o.0.len());
        Poly(
            (0..n)
                .map(|i| self.0.get(i).unwrap_or(&0) + o.0.get(i).unwrap_or(&0))
                .collect(),
        )
    }
}
impl Add for Poly {
    type Output = Poly;
    fn add(self, o: Poly) -> Poly {
        &self + &o
    }
}
impl Mul<i64> for &Poly {
    type Output = Poly;
    fn mul(self, k: i64) -> Poly {
        Poly(self.0.iter().map(|x| x * k).collect())
    }
}
impl Neg for Poly {
    type Output = Poly;
    fn neg(self) -> Poly {
        &self * -1
    }
}
impl Neg for &Poly {
    type Output = Poly;
    fn neg(self) -> Poly {
        self * -1
    }
}
impl AddAssign<i64> for Poly {
    fn add_assign(&mut self, k: i64) {
        self.0[0] += k;
    }
}
fn main() {
    let a = Bits(0b1100);
    let b = Bits(0b1010);
    println!("{:?} {:?} {:?} {:?}", a & b, a | b, a | 1u8, !a);
    let mut c = a;
    c ^= b;
    println!("{:?} {:?} {} {}", c, c << 1, c[1], c[0]);
    println!("{:?}", BitAnd::bitand(a, b));
    println!("{:?}", [a, b].into_iter().fold(Bits(0), BitOr::bitor));
    let p = Poly(vec![1, 2]);
    let q = Poly(vec![0, 1, 5]);
    println!("{:?} {:?}", &p + &q, -&p);
    let mut r = p.clone() + q.clone();
    r += 10;
    println!("{:?} {:?}", r, -p);
    println!(
        "{:?}",
        [1i64, 2, 3]
            .iter()
            .copied()
            .map(Neg::neg)
            .collect::<Vec<i64>>()
    );
}
