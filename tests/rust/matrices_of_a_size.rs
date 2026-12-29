#[derive(Debug, Clone, Copy, PartialEq)]
struct Matrix<const R: usize, const C: usize> { data: [[i64; C]; R] }
impl<const R: usize, const C: usize> Matrix<R, C> {
    fn zero() -> Self { Matrix { data: [[0; C]; R] } }
    fn transpose(&self) -> Matrix<C, R> {
        let mut out = Matrix::<C, R>::zero();
        for r in 0..R { for c in 0..C { out.data[c][r] = self.data[r][c]; } }
        out
    }
    fn mul<const K: usize>(&self, other: &Matrix<C, K>) -> Matrix<R, K> {
        let mut out = Matrix::<R, K>::zero();
        for i in 0..R { for j in 0..K { for k in 0..C { out.data[i][j] += self.data[i][k] * other.data[k][j]; } } }
        out
    }
}
fn sum<const N: usize>(a: [i32; N]) -> i32 { a.iter().sum() }
fn first_n<const N: usize>(v: &[i32]) -> [i32; N] { let mut out = [0; N]; out.copy_from_slice(&v[..N]); out }
fn main() {
    let m = Matrix { data: [[1, 2, 3], [4, 5, 6]] };
    println!("{:?}", m.transpose());
    println!("{:?}", m.mul(&m.transpose()).data);
    println!("{} {}", sum([1, 2, 3]), sum([4; 5]));
    println!("{:?}", first_n::<2>(&[7, 8, 9]));
}
