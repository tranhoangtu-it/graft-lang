use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cell { Dead = 0, Alive = 1 }

struct Universe { width: usize, height: usize, cells: Vec<Cell> }

impl Universe {
    fn from_str(s: &str) -> Universe {
        let lines: Vec<&str> = s.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
        let height = lines.len();
        let width = lines[0].len();
        let cells = lines.iter().flat_map(|l| l.bytes().map(|b| if b == b'#' { Cell::Alive } else { Cell::Dead })).collect();
        Universe { width, height, cells }
    }
    fn index(&self, row: usize, col: usize) -> usize { row * self.width + col }
    fn live_neighbors(&self, row: usize, col: usize) -> u8 {
        let mut count = 0;
        for dr in [self.height - 1, 0, 1].iter().cloned() {
            for dc in [self.width - 1, 0, 1] {
                if dr == 0 && dc == 0 { continue; }
                let r = (row + dr) % self.height;
                let c = (col + dc) % self.width;
                count += self.cells[self.index(r, c)] as u8;
            }
        }
        count
    }
    fn tick(&mut self) {
        let mut next = self.cells.clone();
        for row in 0..self.height {
            for col in 0..self.width {
                let i = self.index(row, col);
                next[i] = match (self.cells[i], self.live_neighbors(row, col)) {
                    (Cell::Alive, x) if x < 2 => Cell::Dead,
                    (Cell::Alive, 2) | (Cell::Alive, 3) => Cell::Alive,
                    (Cell::Alive, x) if x > 3 => Cell::Dead,
                    (Cell::Dead, 3) => Cell::Alive,
                    (otherwise, _) => otherwise,
                };
            }
        }
        self.cells = next;
    }
}

impl fmt::Display for Universe {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for line in self.cells.as_slice().chunks(self.width) {
            for &cell in line {
                let symbol = if cell == Cell::Dead { '.' } else { '#' };
                write!(f, "{}", symbol)?;
            }
            write!(f, "\n")?;
        }
        Ok(())
    }
}

fn main() {
    let mut u = Universe::from_str("
        ......
        ..#...
        ...#..
        .###..
        ......
        ......");
    for gen in 0..3 {
        println!("gen {gen}: {} alive", u.cells.iter().filter(|&&c| c == Cell::Alive).count());
        println!("{}", u);
        u.tick();
    }
    println!("{}", Cell::Alive as i32 + 1);
}
