use std::ops::{Add, AddAssign, Mul, Neg, Sub};
#[derive(Debug, Clone, PartialEq)] struct Matrix<T> { rows: usize, cols: usize, data: Vec<T> }
impl<T> Matrix<T> where T: Copy + Default + Add<Output = T> + Mul<Output = T> + AddAssign {
    fn new(rows: usize, cols: usize) -> Self { Matrix { rows, cols, data: vec![T::default(); rows * cols] } }
    fn from(rows: Vec<Vec<T>>) -> Self { let r = rows.len(); let c = rows[0].len(); Matrix { rows: r, cols: c, data: rows.into_iter().flatten().collect() } }
    fn at(&self, r: usize, c: usize) -> T { self.data[r * self.cols + c] }
    fn mul(&self, o: &Matrix<T>) -> Option<Matrix<T>> { if self.cols != o.rows { return None; } let mut m = Matrix::new(self.rows, o.cols); for i in 0..self.rows { for j in 0..o.cols { let mut s = T::default(); for k in 0..self.cols { s += self.at(i, k) * o.at(k, j); } m.data[i * o.cols + j] = s; } } Some(m) }
}
fn clamp_diff<T: PartialOrd + Sub<Output = T> + Neg<Output = T> + Copy>(a: T, b: T, lim: T) -> T { let d = a - b; if d > lim { lim } else if d < -lim { -lim } else { d } }
fn powers<T: Mul<Output = T> + Copy>(x: T, n: usize) -> Vec<T> { let mut v = vec![x]; for i in 1..n { let l = v[i - 1]; v.push(l * x); } v }
fn wrap_sum(v: &[u8]) -> u8 { v.iter().fold(0u8, |a, b| a.wrapping_add(*b)) }
fn main() {
    let a = Matrix::from(vec![vec![1, 2], vec![3, 4]]); println!("{:?}", a.mul(&a)); println!("{:?}", a.mul(&Matrix::new(3, 1)));
    let f = Matrix::from(vec![vec![0.5f32, 1.5]]); let g = Matrix::from(vec![vec![0.1f32], vec![0.2]]); println!("{:?}", f.mul(&g).unwrap().data);
    println!("{} {} {}", clamp_diff(10, 3, 5), clamp_diff(1.0, 3.5, 2.0), clamp_diff(1i8, 2, 5));
    println!("{:?} {:?} {}", powers(3u8, 5), powers(0.5, 3), wrap_sum(&[200, 100]));
}
