use std::ops::{Add, AddAssign, Sub, SubAssign, Mul, MulAssign, Div, DivAssign, Rem, RemAssign, Neg};

#[derive(Debug, Clone, Copy, PartialEq)]
struct V(i64);

impl Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0) } }
impl Sub for V { type Output = V; fn sub(self, o: V) -> V { V(self.0 - o.0) } }
impl Mul for V { type Output = V; fn mul(self, o: V) -> V { V(self.0 * o.0) } }
impl Div for V { type Output = V; fn div(self, o: V) -> V { V(self.0 / o.0) } }
impl Rem for V { type Output = V; fn rem(self, o: V) -> V { V(self.0 % o.0) } }
impl Neg for V { type Output = V; fn neg(self) -> V { V(-self.0) } }
impl AddAssign for V { fn add_assign(&mut self, o: V) { *self = *self + o; } }
impl SubAssign for V { fn sub_assign(&mut self, o: V) { *self = *self - o; } }
impl MulAssign for V { fn mul_assign(&mut self, o: V) { *self = *self * o; } }
impl DivAssign for V { fn div_assign(&mut self, o: V) { *self = *self / o; } }
impl RemAssign for V { fn rem_assign(&mut self, o: V) { *self = *self % o; } }

// The other way round: `+` is said with `+=`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct W { x: i64, y: i64 }
impl AddAssign for W { fn add_assign(&mut self, o: W) { self.x += o.x; self.y += o.y; } }
impl Add for W { type Output = W; fn add(mut self, o: W) -> W { self += o; self } }
impl SubAssign for W { fn sub_assign(&mut self, o: W) { self.x -= o.x; self.y -= o.y; } }
impl Sub for W { type Output = W; fn sub(self, o: W) -> W { let mut r = self; r -= o; r } }
impl MulAssign<i64> for W { fn mul_assign(&mut self, k: i64) { self.x *= k; self.y *= k; } }
impl Mul<i64> for W { type Output = W; fn mul(mut self, k: i64) -> W { self *= k; self } }

// A sum that is kept in a field, and one that is not a copy.
#[derive(Debug, Clone, PartialEq)]
struct Text(String);
impl Add for Text { type Output = Text; fn add(self, o: Text) -> Text { Text(format!("{}{}", self.0, o.0)) } }
impl AddAssign for Text { fn add_assign(&mut self, o: Text) { *self = self.clone() + o; } }

struct Total { sum: V, count: i64 }
impl Total { fn put(&mut self, v: V) { self.sum += v; self.count += 1; } }

fn main() {
    let mut a = V(1);
    a += V(2); println!("{:?}", a);
    a -= V(10); println!("{:?}", a);
    a *= V(-6); println!("{:?}", a);
    a /= V(4); println!("{:?}", a);
    a %= V(7); println!("{:?}", a);
    a = a + V(1); println!("{:?} {:?}", a, -a);
    let mut w = W { x: 1, y: 2 };
    w += W { x: 10, y: 20 }; println!("{:?}", w);
    w = w + W { x: 1, y: 1 }; println!("{:?}", w);
    w -= W { x: 2, y: 2 }; println!("{:?} {:?}", w, w - W { x: 1, y: 1 });
    w *= 3; println!("{:?} {:?}", w, w * 2);
    let mut t = Text("ab".to_string());
    t += Text("cd".to_string()); println!("{:?}", t);
    let mut all = Total { sum: V(0), count: 0 };
    for i in 1..=4 { all.put(V(i)); }
    println!("{:?} {}", all.sum, all.count);
    let mut list = vec![V(1), V(2)];
    list[1] += V(40); list[0] -= V(1);
    println!("{:?}", list);
    let total = list.iter().fold(V(0), |mut acc, v| { acc += *v; acc });
    println!("{:?}", total);
}
