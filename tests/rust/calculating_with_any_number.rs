use std::ops::{Add, Mul};
fn dot<T: Add<Output = T> + Mul<Output = T> + Copy + Default>(a: &[T], b: &[T]) -> T { let mut s = T::default(); for i in 0..a.len() { s = s + a[i] * b[i]; } s }
fn total<T: std::iter::Sum<T> + Copy>(v: &[T]) -> T { v.iter().copied().sum() }
#[derive(Debug, Clone, Copy, PartialEq)] struct V2<T> { x: T, y: T }
impl<T: Add<Output = T>> Add for V2<T> { type Output = V2<T>; fn add(self, o: V2<T>) -> V2<T> { V2 { x: self.x + o.x, y: self.y + o.y } } }
fn main() { println!("{} {}", dot(&[1, 2], &[3, 4]), dot(&[0.5], &[4.0])); println!("{} {}", total(&[1, 2, 3]), total(&[0.5, 0.25])); println!("{:?}", V2 { x: 1, y: 2 } + V2 { x: 3, y: 4 }); }
