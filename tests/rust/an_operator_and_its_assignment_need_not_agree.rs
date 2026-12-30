use std::ops::{Add, AddAssign, Mul, MulAssign, Sub};

#[derive(Debug, Clone, Copy, PartialEq)]
struct V {
    x: i32,
    how: &'static str,
}
impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        V {
            x: self.x + o.x,
            how: "add",
        }
    }
}
impl AddAssign for V {
    fn add_assign(&mut self, o: V) {
        self.x += o.x;
        self.how = "add_assign";
    }
}
impl Mul<i32> for V {
    type Output = V;
    fn mul(self, k: i32) -> V {
        V {
            x: self.x * k,
            how: "mul",
        }
    }
}
impl MulAssign<i32> for V {
    fn mul_assign(&mut self, k: i32) {
        self.x *= k;
        self.how = "mul_assign";
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        V {
            x: self.x - o.x,
            how: "sub",
        }
    }
}
struct W {
    v: V,
}
fn of_a_number_with_a_name() {
    let one = V { x: 1, how: "new" };
    let mut a = V { x: 5, how: "new" };
    a = a + one;
    println!("{:?}", a);
    a += one;
    println!("{:?}", a);
    let k = 3;
    a = a * k;
    println!("{:?}", a);
    a *= k;
    println!("{:?}", a);
    a = a - one;
    println!("{:?}", a);
    let mut w = W { v: a };
    w.v = w.v + one;
    println!("{:?}", w.v);
    w.v += one;
    println!("{:?}", w.v);
    let mut n = 4;
    let m = 2;
    n = n + m;
    n = n * m;
    n += m;
    println!("{}", n);
    let mut l = vec![a, one];
    l[1] = l[1] + one;
    println!("{:?}", l[1]);
    l[1] += one;
    println!("{:?}", l[1]);
    a = one + a;
    println!("{:?}", a);
}

#[derive(Debug, Clone)]
struct M {
    d: Vec<f64>,
}
impl Add<&M> for M {
    type Output = M;
    fn add(self, o: &M) -> M {
        M {
            d: self.d.iter().zip(&o.d).map(|(a, b)| a + b).collect(),
        }
    }
}
impl AddAssign<&M> for M {
    fn add_assign(&mut self, o: &M) {
        for (a, b) in self.d.iter_mut().zip(&o.d) {
            *a += b;
        }
    }
}
fn of_lists_and_texts() {
    let b = M { d: vec![1.0, 2.0] };
    let mut a = M { d: vec![0.5, 0.5] };
    for _ in 0..3 {
        a = a + &b;
        a += &b;
    }
    println!("{:?}", a);
    let mut s = String::from("x");
    let t = "y";
    s = s + t;
    s += t;
    println!("{}", s);
}

fn main() {
    of_a_number_with_a_name();
    of_lists_and_texts();
}
