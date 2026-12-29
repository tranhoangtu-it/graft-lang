const WORDS: [&str; 3] = ["a", "b", "c"];
const N: [i32; 2] = [1, 2];
static M: [&str; 2] = ["a", "b"];
struct A {
    x: i32,
    name: &'static str,
}
static A1: [A; 2] = [A { x: 1, name: "p" }, A { x: 2, name: "q" }];
const GRID: [[u8; 3]; 2] = [[1, 2, 3], [4, 5, 6]];
const PAIRS: [(&str, i32); 2] = [("x", 1), ("y", 2)];
const DIRS: [(i32, i32); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];
struct Board {
    cells: [[char; 3]; 3],
    names: [String; 2],
}
fn width(g: &[[u8; 3]; 2]) -> usize {
    g[0].len() * g.len()
}
fn main() {
    println!("{:?} {:?} {:?} {} {}", WORDS, N, M, A1[1].x, A1[0].name);
    for w in WORDS.iter() {
        print!("{w} ");
    }
    for (i, w) in M.iter().enumerate() {
        print!("{i}{w} ");
    }
    println!("{}", GRID[1][2]);
    for row in &GRID {
        println!("{}", row.iter().map(|x| *x as u32).sum::<u32>());
    }
    for (n, v) in PAIRS {
        println!("{n}{v}");
    }
    for (n, v) in PAIRS.iter() {
        println!("{n}{v}");
    }
    let s: i32 = DIRS.iter().map(|(a, b)| a * 2 + b).sum();
    println!("{s} {}", width(&GRID));
    let mut b = Board {
        cells: [['.'; 3]; 3],
        names: ["a".to_string(), "b".to_string()],
    };
    b.cells[1][1] = 'x';
    println!("{:?} {}", b.cells, b.names[1]);
    let mut copy = GRID;
    copy[0][0] = 9;
    println!("{:?} {:?}", copy[0], GRID[0]);
    let local: [&str; 2] = ["m", "n"];
    println!("{}", local.join("-"));
    let names: [String; 2] = [String::from("a"), String::from("b")];
    println!("{}", names.len());
}
