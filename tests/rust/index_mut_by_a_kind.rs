use std::ops::{Index, IndexMut};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Color {
    Red,
    Green,
    Blue,
}

struct Counts {
    red: Vec<String>,
    green: Vec<String>,
    blue: Vec<String>,
}

impl Index<Color> for Counts {
    type Output = Vec<String>;
    fn index(&self, c: Color) -> &Vec<String> {
        match c {
            Color::Red => &self.red,
            Color::Green => &self.green,
            Color::Blue => &self.blue,
        }
    }
}
impl IndexMut<Color> for Counts {
    fn index_mut(&mut self, c: Color) -> &mut Vec<String> {
        match c {
            Color::Red => &mut self.red,
            Color::Green => &mut self.green,
            Color::Blue => &mut self.blue,
        }
    }
}

struct Grid {
    w: usize,
    cells: Vec<u8>,
}
impl Index<(usize, usize)> for Grid {
    type Output = u8;
    fn index(&self, (x, y): (usize, usize)) -> &u8 {
        &self.cells[y * self.w + x]
    }
}
impl IndexMut<(usize, usize)> for Grid {
    fn index_mut(&mut self, (x, y): (usize, usize)) -> &mut u8 {
        &mut self.cells[y * self.w + x]
    }
}

fn main() {
    let mut c = Counts {
        red: vec![],
        green: vec![],
        blue: vec![],
    };
    c[Color::Red].push("apple".to_string());
    c[Color::Blue].push("sky".to_string());
    c[Color::Red].push("rose".to_string());
    c[Color::Green] = vec!["leaf".to_string()];
    c[Color::Red][0].push_str("s");
    c[Color::Blue].clear();
    println!("{:?} {:?} {:?}", c.red, c.green, c.blue);
    println!("{}", c[Color::Red].len());
    let mut g = Grid {
        w: 3,
        cells: vec![0; 6],
    };
    g[(1, 1)] = 5;
    g[(2, 0)] += 2;
    g[(0, 1)] = g[(1, 1)] + 1;
    println!("{:?} {}", g.cells, g[(1, 1)]);
}
