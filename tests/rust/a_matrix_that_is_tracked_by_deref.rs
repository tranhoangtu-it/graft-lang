use std::fmt::{self, Display};
use std::ops::{Deref, DerefMut, Index, IndexMut};
#[derive(Debug, Clone, Default)]
struct Matrix {
    rows: usize,
    cols: usize,
    data: Vec<f64>,
}
impl Matrix {
    fn new(rows: usize, cols: usize) -> Self {
        Matrix {
            rows,
            cols,
            data: vec![0.0; rows * cols],
        }
    }
}
impl Index<(usize, usize)> for Matrix {
    type Output = f64;
    fn index(&self, (r, c): (usize, usize)) -> &f64 {
        &self.data[r * self.cols + c]
    }
}
impl IndexMut<(usize, usize)> for Matrix {
    fn index_mut(&mut self, (r, c): (usize, usize)) -> &mut f64 {
        &mut self.data[r * self.cols + c]
    }
}
impl Display for Matrix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let p = f.precision().unwrap_or(1);
        for r in 0..self.rows {
            let line: Vec<String> = (0..self.cols)
                .map(|c| format!("{:>8.*}", p, self[(r, c)]))
                .collect();
            writeln!(f, "{}", line.join(" "))?;
        }
        Ok(())
    }
}
struct Tracked {
    m: Matrix,
    writes: usize,
}
impl Deref for Tracked {
    type Target = Matrix;
    fn deref(&self) -> &Matrix {
        &self.m
    }
}
impl DerefMut for Tracked {
    fn deref_mut(&mut self) -> &mut Matrix {
        self.writes += 1;
        &mut self.m
    }
}
fn trace(m: &Matrix) -> f64 {
    (0..m.rows).map(|i| m[(i, i)]).sum()
}
fn bump(m: &mut Matrix) {
    for x in m.data.iter_mut() {
        *x += 1.0;
    }
}
fn main() {
    let mut t = Tracked {
        m: Matrix::new(2, 2),
        writes: 0,
    };
    t[(0, 0)] = 2.5;
    t[(1, 1)] += 4.0;
    println!("{} {} {}", t.rows, t.cols, t.data.len());
    println!("{} {}", trace(&t), t.writes);
    bump(&mut t);
    println!("{:.3}", *t);
    print!("{}", t.m);
    println!("{}", t.writes);
    let copy = t.clone();
    println!("{:?}", copy);
    t.data[3] = 9.0;
    t.rows = 1;
    println!("{} {:?}", t.writes, t.data);
}
