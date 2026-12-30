use std::fmt;
struct Matrix { rows: usize, cols: usize, data: Vec<f64> }
impl fmt::Debug for Matrix { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    writeln!(f, "Matrix {}x{} [", self.rows, self.cols)?;
    for r in 0..self.rows { write!(f, "  ")?; for c in 0..self.cols { if c > 0 { write!(f, ", ")?; } write!(f, "{:6.2}", self.data[r * self.cols + c])?; } writeln!(f)?; }
    write!(f, "]") } }
struct Grid(Vec<Vec<char>>);
impl fmt::Debug for Grid { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { for (i, row) in self.0.iter().enumerate() { if i > 0 { writeln!(f)?; } for c in row { write!(f, "{c}")?; } } Ok(()) } }
fn main() { let m = Matrix { rows: 2, cols: 2, data: vec![1.0, 2.5, -3.0, 100.0] }; println!("{:?}", m); println!("{:#?}", Some(m)); let g = Grid(vec![vec!['a', 'b'], vec!['c', 'd']]); println!("{:?}", g); println!("{:?}", (1, g)); }
