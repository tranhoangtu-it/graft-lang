mod cfg {
    pub const SIZE: usize = 4;
    pub const WIDTH: usize = 8;
    pub const NAMES: [&str; 3] = ["a", "b", "c"];
    pub static TABLE: [i32; SIZE] = [1, 2, 3, 4];
    pub const DOUBLE: usize = SIZE * 2;
    pub mod sub {
        pub const K: i32 = super::SIZE as i32 + 1;
    }
}
use cfg::{SIZE, WIDTH};
struct Grid {
    cells: [[u8; SIZE]; cfg::DOUBLE],
}
fn main() {
    let g = Grid {
        cells: [[7; SIZE]; cfg::DOUBLE],
    };
    println!("{} {} {}", g.cells.len(), g.cells[0].len(), g.cells[1][2]);
    println!("[{:>WIDTH$}] [{:<w$}] {WIDTH}", 5, 6, w = WIDTH);
    let s: i32 = cfg::TABLE.iter().sum();
    println!("{} {} {}", s, cfg::NAMES[1], cfg::sub::K);
    match 4usize {
        SIZE => println!("size"),
        cfg::DOUBLE => println!("double"),
        _ => println!("other"),
    }
    for n in cfg::NAMES.iter() {
        print!("{n}");
    }
    println!();
    println!("{}", cfg::NAMES.len());
}
