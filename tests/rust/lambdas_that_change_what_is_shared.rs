use std::cell::{Cell, RefCell};
use std::collections::*;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

// How often and in which order lambdas are called that change something in a `Cell` or a `RefCell`.
fn main() {
    until_found();
    in_order();
    a_cache_that_counts();
    looks_that_stop();
    through_functions();
    numbers_given_out();
    a_cache_filled_first();
    elements_with_cells();
    a_grid_of_cells();
    shared_elements();
    drawn_for_what_it_does();
    a_pool();
    an_option_looked_into();
}

fn until_found() {
    let n = Cell::new(0);
    let v = [5, 3, 5, 1];
    let r = v
        .iter()
        .map(|x| {
            n.set(n.get() + 1);
            x * 2
        })
        .find(|x| *x == 6);
    println!("{:?} {}", r, n.get());
}

fn in_order() {
    let log = RefCell::new(vec![]);
    let v = [5, 3, 5, 1];
    let r = v
        .iter()
        .map(|x| {
            log.borrow_mut().push(*x);
            x * 2
        })
        .take(2)
        .collect::<Vec<_>>();
    println!("{:?} {:?}", r, log.borrow());
    let r = v
        .iter()
        .filter(|x| {
            log.borrow_mut().push(**x * 10);
            **x > 3
        })
        .map(|x| {
            log.borrow_mut().push(*x);
            *x
        })
        .count();
    println!("{} {:?}", r, log.borrow());
}

struct Cache2 {
    m: RefCell<HashMap<u64, u64>>,
    miss: Cell<u32>,
}
impl Cache2 {
    fn sq(&self, x: u64) -> u64 {
        if let Some(y) = self.m.borrow().get(&x) {
            return *y;
        }
        self.miss.set(self.miss.get() + 1);
        self.m.borrow_mut().insert(x, x * x);
        x * x
    }
}
fn a_cache_that_counts() {
    let c = Cache2 {
        m: RefCell::new(HashMap::new()),
        miss: Cell::new(0),
    };
    println!(
        "{:?} {}",
        (1..100).map(|x| c.sq(x)).find(|y| *y > 50),
        c.miss.get()
    );
    println!(
        "{} {}",
        [1u64, 2, 3].iter().map(|x| c.sq(*x)).any(|y| y == 4),
        c.miss.get()
    );
    println!(
        "{:?} {}",
        (200..300).map(|x| c.sq(x)).take(3).collect::<Vec<_>>(),
        c.miss.get()
    );
}

fn looks_that_stop() {
    let n = Cell::new(0);
    let v = [1, 2, 3, 4];
    let a = v.iter().any(|x| {
        n.set(n.get() + 1);
        *x == 2
    });
    println!("{} {}", a, n.get());
    let b: Vec<i32> = v
        .iter()
        .map(|x| {
            n.set(n.get() + 1);
            x * 2
        })
        .take_while(|x| *x < 5)
        .collect();
    println!("{:?} {}", b, n.get());
    let c = v
        .iter()
        .map(|x| {
            n.set(n.get() + 1);
            x * 3
        })
        .position(|x| x == 6);
    println!("{:?} {}", c, n.get());
    let s: i32 = v
        .iter()
        .map(|x| {
            n.set(n.get() + x);
            n.get()
        })
        .sum();
    println!("{} {}", s, n.get());
}

fn note(log: &RefCell<Vec<String>>, w: &str) {
    log.borrow_mut().push(w.to_string());
}
fn deep(log: &RefCell<Vec<String>>, x: i32) -> i32 {
    note(log, &format!("d{}", x));
    x + 1
}
fn through_functions() {
    let log = RefCell::new(Vec::new());
    let v = vec![1, 2, 3];
    let r: Vec<i32> = v
        .iter()
        .map(|x| deep(&log, *x))
        .filter(|x| {
            note(&log, &format!("f{}", x));
            x % 2 == 0
        })
        .collect();
    println!("{:?} {:?}", r, log.borrow());
    let f = v.iter().map(|x| deep(&log, *x)).next();
    println!("{:?} {}", f, log.borrow().len());
}

struct Counter5 {
    n: Cell<u32>,
}
impl Counter5 {
    fn next_id(&self) -> u32 {
        self.n.set(self.n.get() + 1);
        self.n.get()
    }
}
struct App5 {
    ids: Counter5,
    names: RefCell<Vec<String>>,
}
impl App5 {
    fn add(&self, s: &str) -> u32 {
        self.names.borrow_mut().push(s.to_string());
        self.ids.next_id()
    }
}
fn numbers_given_out() {
    let a = App5 {
        ids: Counter5 { n: Cell::new(0) },
        names: RefCell::new(vec![]),
    };
    a.ids.next_id();
    a.add("x");
    ["y", "z"].iter().for_each(|s| {
        a.add(s);
    });
    let v: Vec<u32> = ["p", "q", "r"].iter().skip(1).map(|s| a.add(s)).collect();
    println!("{:?} {:?} {}", v, a.names.borrow(), a.ids.next_id());
}

struct Cache6 {
    m: RefCell<HashMap<u64, u64>>,
    miss: Cell<u32>,
}
impl Cache6 {
    fn get(&self, n: u64) -> u64 {
        if n < 2 {
            return n;
        }
        if let Some(x) = self.m.borrow().get(&n) {
            return *x;
        }
        self.miss.set(self.miss.get() + 1);
        let r = self.get(n - 1) + self.get(n - 2);
        self.m.borrow_mut().insert(n, r);
        r
    }
}
fn a_cache_filled_first() {
    let c = Cache6 {
        m: RefCell::new(HashMap::new()),
        miss: Cell::new(0),
    };
    c.get(10);
    println!("{} {}", c.get(20), c.miss.get());
    let v = vec![1u64, 2, 3];
    println!(
        "{:?} {:?}",
        v.first().map(|x| c.get(*x)),
        v.iter().map(|x| c.get(*x)).max()
    );
}

fn elements_with_cells() {
    let v = vec![RefCell::new(vec![1]), RefCell::new(vec![2])];
    for c in &v {
        c.borrow_mut().push(5);
    }
    v[1].borrow_mut().push(6);
    v.iter().for_each(|c| c.borrow_mut().push(7));
    let n: usize = v
        .iter()
        .map(|c| {
            c.borrow_mut().push(8);
            c.borrow().len()
        })
        .sum();
    println!("{} {:?}", n, v);
    let big = v.iter().filter(|c| c.borrow().len() > 4).count();
    println!("{}", big);
    let l = v.iter().skip(1).map(|c| c.borrow().len()).max();
    println!("{:?}", l);
}

fn a_grid_of_cells() {
    let grid = vec![vec![Cell::new(1), Cell::new(2)], vec![Cell::new(3)]];
    for row in &grid {
        for c in row {
            c.set(c.get() * 10);
        }
    }
    for row in grid.iter() {
        for c in row.iter() {
            c.set(c.get() + 1);
        }
    }
    grid[0][1].set(0);
    let s: i32 = grid.iter().flatten().map(|c| c.get()).sum();
    println!("{} {:?}", s, grid);
}

struct SqSharedElements {
    s: i32,
    seen: Cell<i32>,
}
impl SqSharedElements {
    fn area(&self) -> i32 {
        self.seen.set(self.seen.get() + 1);
        self.s * self.s
    }
    fn new(s: i32) -> SqSharedElements {
        SqSharedElements {
            s,
            seen: Cell::new(0),
        }
    }
}
fn counts_9(v: &[SqSharedElements]) -> Vec<i32> {
    v.iter().map(|q| q.seen.get()).collect()
}
fn shared_elements() {
    let v: Vec<SqSharedElements> = (1..5).map(SqSharedElements::new).collect();
    let b: Vec<Rc<SqSharedElements>> = (1..4).map(|i| Rc::new(SqSharedElements::new(i))).collect();
    for q in b.iter().rev().skip(1) {
        q.area();
    }
    let l = b.last().unwrap();
    l.area();
    let big: Vec<_> = b.iter().filter(|q| q.s > 1).cloned().collect();
    big[0].area();
    println!("{:?}", b.iter().map(|q| q.seen.get()).collect::<Vec<_>>());
    println!("{:?}", counts_9(&v));
}

trait Shape10 {
    fn draw(&self) -> i32;
}
struct ADrawnForWhatItDoes {
    log: Rc<RefCell<Vec<i32>>>,
    n: i32,
}
impl Shape10 for ADrawnForWhatItDoes {
    fn draw(&self) -> i32 {
        self.log.borrow_mut().push(self.n);
        self.n
    }
}
fn drawn_for_what_it_does() {
    let log = Rc::new(RefCell::new(vec![]));
    let v: Vec<Box<dyn Shape10>> = vec![
        Box::new(ADrawnForWhatItDoes {
            log: log.clone(),
            n: 1,
        }),
        Box::new(ADrawnForWhatItDoes {
            log: Rc::clone(&log),
            n: 2,
        }),
    ];
    for s in v.iter().rev() {
        s.draw();
    }
    let t: i32 = v.iter().skip(1).map(|s| s.draw()).sum();
    println!("{} {:?}", t, log.borrow());
}

fn a_pool() {
    let pool: Vec<Arc<Mutex<Vec<i32>>>> = (0..3).map(|i| Arc::new(Mutex::new(vec![i]))).collect();
    for p in pool.iter().skip(1) {
        p.lock().unwrap().push(9);
    }
    pool.last().unwrap().lock().unwrap().push(8);
    let all: Vec<Vec<i32>> = pool.iter().map(|p| p.lock().unwrap().to_vec()).collect();
    println!("{:?}", all);
    let hs: Vec<_> = pool
        .iter()
        .cloned()
        .map(|p| {
            std::thread::spawn(move || {
                p.lock().unwrap().push(1);
                p.lock().unwrap().len()
            })
        })
        .collect();
    for h in hs {
        println!("{}", h.join().unwrap());
    }
}

struct SqAnOptionLookedInto {
    s: i32,
    seen: Cell<i32>,
}
impl SqAnOptionLookedInto {
    fn area(&self) -> i32 {
        self.seen.set(self.seen.get() + 1);
        self.s * self.s
    }
    fn new(s: i32) -> SqAnOptionLookedInto {
        SqAnOptionLookedInto {
            s,
            seen: Cell::new(0),
        }
    }
}
fn counts_12(v: &[SqAnOptionLookedInto]) -> Vec<i32> {
    v.iter().map(|q| q.seen.get()).collect()
}
fn an_option_looked_into() {
    let v: Vec<SqAnOptionLookedInto> = (1..5).map(SqAnOptionLookedInto::new).collect();
    let o = Some(SqAnOptionLookedInto::new(7));
    if let Some(q) = &o {
        println!("{}", q.area());
    }
    println!("{}", o.as_ref().unwrap().area());
    println!("{:?}", o.map(|q| q.seen.get()));
    println!("{:?}", counts_12(&v));
}
