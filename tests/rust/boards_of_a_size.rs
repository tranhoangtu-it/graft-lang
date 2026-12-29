const SIDE: usize = 3;
struct Board<const N: usize> { cells: [[char; N]; N], moves: usize }
impl<const N: usize> Board<N> {
    fn new() -> Self { Board { cells: [['.'; N]; N], moves: 0 } }
    fn play(&mut self, r: usize, c: usize) -> Result<(), String> { if r >= N || c >= N { return Err(format!("({}, {}) is off a {}x{} board", r, c, N, N)); } self.cells[r][c] = if self.moves % 2 == 0 { 'x' } else { 'o' }; self.moves += 1; Ok(()) }
    fn row(&self, r: usize) -> String { self.cells[r].iter().collect() }
}
type Small = Board<2>;
fn main() {
    let mut b = Board::<SIDE>::new(); let mut c: Board<{ SIDE }> = Board::new(); let d = Small::new();
    println!("{:?} {:?} {:?}", b.play(0, 1), b.play(3, 0), c.play(2, 2));
    println!("{} {} {}", b.row(0), c.row(2), d.row(1));
}
