use std::fmt;
#[derive(Debug, Clone, Copy, PartialEq)]
struct V2 {
    x: i32,
    y: i32,
}
mod ops {
    use super::V2;
    use std::ops::{Add, AddAssign, Index, Mul, Neg};
    impl Add for V2 {
        type Output = V2;
        fn add(self, o: V2) -> V2 {
            V2 {
                x: self.x + o.x,
                y: self.y + o.y,
            }
        }
    }
    impl Mul<i32> for V2 {
        type Output = V2;
        fn mul(self, k: i32) -> V2 {
            V2 {
                x: scaled(self.x, k),
                y: scaled(self.y, k),
            }
        }
    }
    impl Neg for V2 {
        type Output = V2;
        fn neg(self) -> V2 {
            V2 {
                x: -self.x,
                y: -self.y,
            }
        }
    }
    impl AddAssign for V2 {
        fn add_assign(&mut self, o: V2) {
            self.x += o.x;
            self.y += o.y;
        }
    }
    impl Index<usize> for V2 {
        type Output = i32;
        fn index(&self, i: usize) -> &i32 {
            if i == 0 {
                &self.x
            } else {
                &self.y
            }
        }
    }
    fn scaled(a: i32, k: i32) -> i32 {
        a * k
    }
    impl V2 {
        pub fn len2(&self) -> i32 {
            self.x * self.x + self.y * self.y
        }
    }
}
mod text {
    use super::*;
    impl fmt::Display for V2 {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            write!(f, "({}, {})", self.x, self.y)
        }
    }
    impl From<(i32, i32)> for V2 {
        fn from(p: (i32, i32)) -> Self {
            V2 { x: p.0, y: p.1 }
        }
    }
    pub trait Shout {
        fn shout(&self) -> String;
    }
    impl Shout for V2 {
        fn shout(&self) -> String {
            format!("{}!", self)
        }
    }
    impl Shout for i32 {
        fn shout(&self) -> String {
            format!("{}!!", self)
        }
    }
    impl<T: Shout> Shout for Vec<T> {
        fn shout(&self) -> String {
            self.iter().map(|s| s.shout()).collect::<Vec<_>>().join("")
        }
    }
}
use text::Shout;
struct Noisy;
impl text::Shout for Noisy {
    fn shout(&self) -> String {
        "noise".into()
    }
}
impl Drop for Noisy {
    fn drop(&mut self) {
        println!("gone");
    }
}
fn main() {
    let mut a = V2 { x: 1, y: 2 };
    let b: V2 = (3, 4).into();
    println!("{} {} {} {}", a + b, a * 3, -a, a.len2());
    a += b;
    println!("{a} {} {}", a[0], a[1]);
    println!("{} {} {}", a.shout(), 5.shout(), vec![1, 2].shout());
    let n = Noisy;
    let all: Vec<Box<dyn Shout>> = vec![Box::new(n), Box::new(a), Box::new(7)];
    for s in &all {
        println!("{}", s.shout());
    }
}
