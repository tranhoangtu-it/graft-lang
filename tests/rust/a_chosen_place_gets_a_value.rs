use std::fmt::{self, Debug};
struct Shared<T>(std::rc::Rc<T>);
impl<T: Debug> Debug for Shared<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shared").field("value", &&*self.0).finish()
    }
}
struct M {
    hits: u32,
    misses: u32,
    by: [i32; 3],
}
impl M {
    fn note(&mut self, hit: bool) {
        *(if hit {
            &mut self.hits
        } else {
            &mut self.misses
        }) += 1;
    }
    fn set(&mut self, k: usize, v: i32) {
        *(match k {
            0 => &mut self.by[0],
            1 => &mut self.by[1],
            _ => &mut self.by[2],
        }) = v;
    }
}
#[derive(Debug, Default, Clone, PartialEq)]
struct Lane {
    cars: Vec<u8>,
    n: i32,
}
const COLS: usize = 4;
#[derive(Debug)]
struct Board {
    lanes: [Lane; 2],
    columns: [Vec<String>; COLS],
    grid: [[u8; 3]; 2],
    pair: (i32, [i32; 2]),
    id: usize,
}
impl Board {
    fn new() -> Self {
        Board {
            lanes: Default::default(),
            columns: Default::default(),
            grid: Default::default(),
            pair: Default::default(),
            id: Default::default(),
        }
    }
}
const KEYWORDS: [&str; 3] = ["if", "fn", "let"];
fn main() {
    println!("{:?}", Shared(std::rc::Rc::new(5)));
    let mut m = M {
        hits: 0,
        misses: 0,
        by: [0; 3],
    };
    m.note(true);
    m.note(true);
    m.note(false);
    m.set(1, 7);
    m.set(5, 8);
    println!("{} {} {:?}", m.hits, m.misses, m.by);
    let (mut a, mut b) = (1, 2);
    *(if a > b { &mut a } else { &mut b }) *= 10;
    *(if a > b {
        &mut a
    } else if a == 1 {
        &mut a
    } else {
        &mut b
    }) = 5;
    println!("{a} {b}");
    let mut board = Board::new();
    board.lanes[1].cars.push(3);
    board.columns[3].push("x".to_string());
    board.grid[1][2] = 9;
    println!("{board:?}");
    let src = "if x";
    println!(
        "{} {}",
        KEYWORDS.contains(&&src[0..2]),
        KEYWORDS.contains(&&src[3..])
    );
    let x = 5;
    let y = &&x;
    println!("{}", **y + 1);
    let slot = if a > 2 { &mut a } else { &mut b };
    *slot += 100;
    println!("{a} {b}");
    let v = vec![1, 2, 3];
    let r = v.iter().filter(|x| x == &&2).count();
    println!("{r}");
}
