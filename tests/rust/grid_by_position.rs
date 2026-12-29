use std::ops::{Index, IndexMut};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cell { Wall, Open, Start, End }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
struct Pos { r: usize, c: usize }
struct Grid { cells: Vec<Cell>, w: usize, h: usize }
impl Index<Pos> for Grid { type Output = Cell; fn index(&self, p: Pos) -> &Self::Output { &self.cells[p.r * self.w + p.c] } }
impl IndexMut<Pos> for Grid { fn index_mut(&mut self, p: Pos) -> &mut Self::Output { &mut self.cells[p.r * self.w + p.c] } }
impl Grid {
    fn parse(s: &str) -> Result<Grid, String> {
        let rows: Vec<&str> = s.lines().collect();
        let w = rows.first().ok_or("empty")?.len();
        let mut cells = Vec::with_capacity(w * rows.len());
        for (r, row) in rows.iter().enumerate() {
            for (c, ch) in row.chars().enumerate() {
                cells.push(match ch { '#' => Cell::Wall, '.' => Cell::Open, 'S' => Cell::Start, 'E' => Cell::End, x => return Err(format!("bad char {:?} at {},{}", x, r, c)) });
            }
        }
        Ok(Grid { cells, w, h: rows.len() })
    }
    fn find(&self, what: Cell) -> Option<Pos> { self.cells.iter().position(|&c| c == what).map(|i| Pos { r: i / self.w, c: i % self.w }) }
    fn neighbors(&self, p: Pos) -> impl Iterator<Item = Pos> + '_ {
        let dirs: [(i32, i32); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];
        dirs.into_iter().filter_map(move |(dr, dc)| {
            let (r, c) = (p.r as i32 + dr, p.c as i32 + dc);
            if r < 0 || c < 0 || r >= self.h as i32 || c >= self.w as i32 { return None; }
            let q = Pos { r: r as usize, c: c as usize };
            if self[q] == Cell::Wall { None } else { Some(q) }
        })
    }
    fn solve(&self) -> Option<usize> {
        let start = self.find(Cell::Start)?;
        let mut dist = vec![usize::MAX; self.cells.len()];
        let mut queue = std::collections::VecDeque::from([start]);
        dist[start.r * self.w + start.c] = 0;
        while let Some(p) = queue.pop_front() {
            let d = dist[p.r * self.w + p.c];
            if self[p] == Cell::End { return Some(d); }
            for q in self.neighbors(p) {
                let i = q.r * self.w + q.c;
                if dist[i] == usize::MAX { dist[i] = d + 1; queue.push_back(q); }
            }
        }
        None
    }
}
fn main() {
    let mut g = Grid::parse("S.#.\n..#E\n....").unwrap();
    println!("{:?}", g.solve());
    g[Pos { r: 2, c: 2 }] = Cell::Wall;
    println!("{:?} {:?}", g.solve(), g[Pos { r: 0, c: 0 }]);
    println!("{:?}", Grid::parse("S?").err());
}
