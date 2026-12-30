use std::fmt;
use std::ops::{Add, Index, IndexMut, Mul, Neg, Sub};

#[derive(Debug, Clone, PartialEq)]
struct Matrix { rows: usize, cols: usize, data: Vec<f64> }

#[derive(Debug, Clone, PartialEq)]
enum MatrixError { Shape { left: (usize, usize), right: (usize, usize) }, Singular }

impl fmt::Display for MatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MatrixError::Shape { left, right } => write!(f, "shapes {}x{} and {}x{} do not fit", left.0, left.1, right.0, right.1),
            MatrixError::Singular => f.write_str("matrix is singular"),
        }
    }
}
impl std::error::Error for MatrixError {}

impl Matrix {
    fn new(rows: usize, cols: usize) -> Self { Matrix { rows, cols, data: vec![0.0; rows * cols] } }
    fn identity(n: usize) -> Self { let mut m = Self::new(n, n); for i in 0..n { m[(i, i)] = 1.0; } m }
    fn from_rows(rows: &[&[f64]]) -> Self {
        let mut m = Matrix::new(rows.len(), rows[0].len());
        for (i, r) in rows.iter().enumerate() { for (j, v) in r.iter().enumerate() { m[(i, j)] = *v; } }
        m
    }
    fn try_mul(&self, other: &Matrix) -> Result<Matrix, MatrixError> {
        if self.cols != other.rows { return Err(MatrixError::Shape { left: (self.rows, self.cols), right: (other.rows, other.cols) }); }
        let mut out = Matrix::new(self.rows, other.cols);
        for i in 0..self.rows { for j in 0..other.cols { out[(i, j)] = (0..self.cols).map(|k| self[(i, k)] * other[(k, j)]).sum(); } }
        Ok(out)
    }
    fn det(&self) -> Result<f64, MatrixError> {
        if self.rows != self.cols { return Err(MatrixError::Shape { left: (self.rows, self.cols), right: (self.cols, self.rows) }); }
        if self.rows == 2 { let d = self[(0, 0)] * self[(1, 1)] - self[(0, 1)] * self[(1, 0)]; return if d.abs() < 1e-12 { Err(MatrixError::Singular) } else { Ok(d) }; }
        Ok(1.0)
    }
    fn write_row(&self, f: &mut fmt::Formatter<'_>, i: usize) -> fmt::Result {
        write!(f, "[")?;
        for j in 0..self.cols { if j > 0 { write!(f, ", ")?; } write!(f, "{:.1}", self[(i, j)])?; }
        write!(f, "]")
    }
}
impl Index<(usize, usize)> for Matrix { type Output = f64; fn index(&self, (r, c): (usize, usize)) -> &f64 { &self.data[r * self.cols + c] } }
impl IndexMut<(usize, usize)> for Matrix { fn index_mut(&mut self, (r, c): (usize, usize)) -> &mut f64 { &mut self.data[r * self.cols + c] } }
impl Add for &Matrix { type Output = Matrix; fn add(self, o: &Matrix) -> Matrix { Matrix { rows: self.rows, cols: self.cols, data: self.data.iter().zip(&o.data).map(|(a, b)| a + b).collect() } } }
impl Sub for Matrix { type Output = Matrix; fn sub(self, o: Matrix) -> Matrix { &self + &(-o) } }
impl Neg for Matrix { type Output = Matrix; fn neg(mut self) -> Matrix { self.data.iter_mut().for_each(|x| *x = -*x); self } }
impl Mul<f64> for Matrix { type Output = Matrix; fn mul(self, k: f64) -> Matrix { Matrix { data: self.data.iter().map(|x| x * k).collect(), ..self } } }
impl fmt::Display for Matrix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for i in 0..self.rows { self.write_row(f, i)?; if i + 1 < self.rows { writeln!(f)?; } }
        Ok(())
    }
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let a = Matrix::from_rows(&[&[1.0, 2.0], &[3.0, 4.0]]);
    let b = Matrix::identity(2);
    println!("{}", a.try_mul(&b)?);
    println!("{}", &a + &b);
    println!("{}", a.clone() - b.clone() * 2.0);
    println!("det {}", a.det()?);
    let c = Matrix::from_rows(&[&[1.0, 2.0], &[2.0, 4.0]]);
    if let Err(e) = c.det() { println!("{e} / {e:?}"); }
    a.try_mul(&Matrix::new(3, 1))?;
    Ok(())
}
fn main() { if let Err(e) = run() { println!("error: {}", e); } }