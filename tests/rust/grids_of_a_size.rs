use std::fmt;
#[derive(Debug, Clone, Copy, PartialEq)]
struct Grid<T, const W: usize, const H: usize> { cells: [[T; W]; H] }
impl<T: Copy + Default + fmt::Display, const W: usize, const H: usize> Grid<T, W, H> {
    fn new() -> Self { Grid { cells: [[T::default(); W]; H] } }
    fn set(&mut self, x: usize, y: usize, v: T) -> bool { if x < W && y < H { self.cells[y][x] = v; true } else { false } }
    fn size(&self) -> (usize, usize) { (W, H) }
    fn flip(&self) -> Grid<T, H, W> { let mut g = Grid::new(); for y in 0..H { for x in 0..W { g.set(y, x, self.cells[y][x]); } } g }
}
impl<T: fmt::Display, const W: usize, const H: usize> fmt::Display for Grid<T, W, H> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { for r in &self.cells { for c in r { write!(f, "{} ", c)?; } writeln!(f)?; } Ok(()) }
}
impl<const N: usize> Default for Bits<N> { fn default() -> Self { Bits { on: [false; N] } } }
struct Bits<const N: usize> { on: [bool; N] }
impl<const N: usize> Bits<N> { fn flip(&mut self, i: usize) { self.on[i % N] = !self.on[i % N]; } fn count(&self) -> usize { self.on.iter().filter(|b| **b).count() } }
fn widths<const N: usize>(rows: &[[i32; N]]) -> usize { N * 100 + rows.len() }
fn many<const N: usize>(lists: [Vec<i32>; N]) -> usize { N * 100 + lists[0].len() }
fn both<const R: usize, const C: usize>(m: [[u8; C]; R]) -> (usize, usize) { (R, C) }
fn pair<const A: usize, const B: usize>(a: &[i32; A], b: &[i32; B]) -> usize { A * 10 + B + a.len() + b.len() }
fn largest<T: PartialOrd + Copy, const N: usize>(a: [T; N]) -> T { let mut m = a[0]; for i in 1..N { if a[i] > m { m = a[i]; } } m }
struct Holder { bits: Bits<4>, grids: Vec<Grid<i32, 2, 1>> }
fn fill<const N: usize>(v: i32) -> [i32; N] { [v; N] }
fn main() {
    let mut g: Grid<i32, 3, 2> = Grid::new();
    println!("{} {} {:?}", g.set(2, 1, 7), g.set(2, 2, 7), g.size());
    print!("{}", g); print!("{}", g.flip()); println!("{:?}", g.flip().size());
    let mut b = Bits::<5>::default(); b.flip(1); b.flip(6); b.flip(7); println!("{} {:?}", b.count(), b.on);
    println!("{} {} {:?} {}", widths(&[[1, 2, 3], [4, 5, 6]]), many([vec![1, 2, 3], vec![]]), both([[1, 2, 3], [4, 5, 6]]), pair(&[1, 2], &[1, 2, 3]));
    println!("{} {}", largest([1.5, 9.25, 3.0]), largest(['a', 'z', 'c', 'd']));
    let h = Holder { bits: Bits::default(), grids: vec![Grid::new(), Grid { cells: [[1, 2]] }] };
    println!("{} {:?} {}", h.bits.on.len(), h.grids[1], h.grids.len());
    let a = fill::<4>(3); let s: i32 = fill::<3>(2).iter().sum(); println!("{:?} {}", a, s);
    let lit = Grid { cells: [['a', 'b'], ['c', 'd'], ['e', 'f']] }; println!("{:?}", lit.size());
}
