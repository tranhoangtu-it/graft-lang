const W: usize = 20;
const H: usize = 10;

#[derive(Clone, PartialEq)]
struct Board {
    cells: [[bool; W]; H],
}

impl Board {
    fn from_points(points: &[(usize, usize)]) -> Self {
        let mut cells = [[false; W]; H];
        for &(r, c) in points {
            cells[r][c] = true;
        }
        Board { cells }
    }

    fn neighbours(&self, r: usize, c: usize) -> usize {
        let mut n = 0;
        for dr in [H - 1, 0, 1] {
            for dc in [W - 1, 0, 1] {
                if (dr, dc) != (0, 0) && self.cells[(r + dr) % H][(c + dc) % W] {
                    n += 1;
                }
            }
        }
        n
    }

    fn step(&self) -> Board {
        let mut next = self.clone();
        for r in 0..H {
            for c in 0..W {
                next.cells[r][c] = matches!(
                    (self.cells[r][c], self.neighbours(r, c)),
                    (true, 2 | 3) | (false, 3)
                );
            }
        }
        next
    }

    fn population(&self) -> usize {
        self.cells.iter().flatten().filter(|&&alive| alive).count()
    }

    fn render(&self) -> String {
        self.cells
            .iter()
            .map(|row| {
                row.iter()
                    .map(|&a| if a { '#' } else { '.' })
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn main() {
    let glider = [(0, 1), (1, 2), (2, 0), (2, 1), (2, 2)];
    let blinker = [(6, 12), (6, 13), (6, 14)];
    let block = [(2, 16), (2, 17), (3, 16), (3, 17)];
    let points: Vec<_> = glider.iter().chain(&blinker).chain(&block).copied().collect();

    let mut board = Board::from_points(&points);
    let mut history = vec![board.clone()];
    for generation in 0..=40 {
        if generation % 10 == 0 {
            println!("generation {generation}, alive {}", board.population());
            println!("{}", board.render());
        }
        board = board.step();
        if let Some(at) = history.iter().position(|b| *b == board) {
            println!("repeat of generation {at} found");
            break;
        }
        history.push(board.clone());
    }
    println!("stored states: {}", history.len());
}
