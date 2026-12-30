use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::{Index, IndexMut};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq)]
struct Grid<T> {
    w: usize,
    h: usize,
    cells: Vec<T>,
    border: T,
}
impl<T: Clone + Default> Grid<T> {
    fn new(w: usize, h: usize) -> Self {
        Grid {
            w,
            h,
            cells: vec![T::default(); w * h],
            border: T::default(),
        }
    }
    fn swap(&mut self, a: (usize, usize), b: (usize, usize)) {
        let t = self[a].clone();
        self[a] = self[b].clone();
        self[b] = t;
    }
    fn fill_row(&mut self, y: usize, x: T) {
        for i in 0..self.w {
            self[(i, y)] = x.clone();
        }
    }
}
impl<T> Index<(usize, usize)> for Grid<T> {
    type Output = T;
    fn index(&self, (x, y): (usize, usize)) -> &T {
        match (x < self.w, y < self.h) {
            (true, true) => &self.cells[y * self.w + x],
            _ => &self.border,
        }
    }
}
impl<T> IndexMut<(usize, usize)> for Grid<T> {
    fn index_mut(&mut self, (x, y): (usize, usize)) -> &mut T {
        match (x < self.w, y < self.h) {
            (true, true) => &mut self.cells[y * self.w + x],
            _ => &mut self.border,
        }
    }
}
struct Game {
    grid: Grid<u8>,
    by: HashMap<String, Grid<i32>>,
    all: Vec<Grid<char>>,
    boxed: Box<Grid<i64>>,
    maybe: Option<Grid<bool>>,
}
impl Game {
    fn tick(&mut self) {
        for y in 0..self.grid.h {
            for x in 0..self.grid.w {
                let n = self.grid[(x, y)] + (x + y) as u8;
                self.grid[(x, y)] = n;
            }
        }
        self.grid[(0, 0)] += 1;
        self.by.get_mut("a").unwrap()[(0, 1)] -= 5;
        self.all[1][(1, 1)] = 'q';
        self.boxed[(1, 0)] = 1 << 40;
        if let Some(g) = &mut self.maybe {
            g[(0, 0)] = true;
        }
        if let Some(g) = self.maybe.as_mut() {
            g[(5, 5)] |= true;
        }
    }
}
fn paint(g: &mut Grid<u8>, at: (usize, usize), v: u8) -> u8 {
    let old = g[at];
    g[at] = v;
    old
}

fn main() {
    let mut g = Game {
        grid: Grid::new(2, 2),
        by: HashMap::new(),
        all: vec![Grid::new(2, 2); 2],
        boxed: Box::new(Grid::new(2, 1)),
        maybe: Some(Grid::new(1, 1)),
    };
    g.by.insert("a".into(), Grid::new(1, 2));
    g.tick();
    g.tick();
    println!("{:?} {}", paint(&mut g.grid, (1, 1), 50), g.grid[(1, 1)]);
    g.grid.swap((0, 0), (1, 1));
    g.grid.fill_row(1, 7);
    g.grid[(9, 9)] = 200;
    println!("{:?}", g.grid);
    println!("{:?} {:?} {:?} {:?}", g.by["a"], g.all[1], g.boxed, g.maybe);
    let shared = Rc::new(RefCell::new(Grid::<i32>::new(2, 2)));
    let other = Rc::clone(&shared);
    other.borrow_mut()[(1, 0)] = 4;
    shared.borrow_mut()[(1, 0)] += 1;
    {
        let mut b = shared.borrow_mut();
        b[(0, 1)] = 9;
        let r = &mut b[(1, 1)];
        *r += 3;
    }
    println!("{:?} {}", other.borrow().cells, shared.borrow()[(1, 0)]);
    let locked = Arc::new(Mutex::new(Grid::<i32>::new(1, 1)));
    let handles: Vec<_> = (0..3)
        .map(|i| {
            let l = Arc::clone(&locked);
            std::thread::spawn(move || {
                l.lock().unwrap()[(0, 0)] += i;
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    println!("{}", locked.lock().unwrap()[(0, 0)]);
    let mut texts: Grid<String> = Grid::new(2, 1);
    texts[(0, 0)].push_str("ab");
    texts[(1, 0)] = format!("{}!", texts[(0, 0)]);
    texts[(0, 0)] += "c";
    let len = texts[(1, 0)].len();
    texts[(1, 0)].insert(len, '?');
    println!("{:?} {}", texts.cells, texts[(0, 0)] == "abc");
    let mut set = |x: usize, v: &str| texts[(x, 0)] = v.to_string();
    set(0, "zero");
    set(1, "one");
    println!("{:?}", texts.cells);
    let mut lists: Grid<Vec<i32>> = Grid::new(1, 2);
    lists[(0, 0)].push(1);
    lists[(0, 1)].extend(vec![5, 4, 3]);
    lists[(0, 1)].sort();
    lists[(0, 1)][0] = 30;
    lists[(0, 1)].iter_mut().for_each(|x| *x += 1);
    let moved = std::mem::take(&mut lists[(0, 1)]);
    println!("{:?} {:?} {:?}", lists.cells, moved, lists[(0, 0)].first());
    while lists[(0, 0)].len() < 3 {
        let n = lists[(0, 0)].len() as i32;
        lists[(0, 0)].push(n);
    }
    println!("{:?} {}", lists[(0, 0)], lists[(0, 0)].iter().sum::<i32>());
}
