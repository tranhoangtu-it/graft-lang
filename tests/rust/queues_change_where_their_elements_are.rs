// The elements of a `VecDeque` are looked at and changed where they are: in a loop, by a `Cell` or
// a `RefCell` that is only lent, from both ends and across the place where its two halves meet.
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

#[derive(Debug)]
struct Job {
    name: String,
    left: Cell<u32>,
    log: RefCell<Vec<u64>>,
}

struct Scheduler {
    jobs: VecDeque<Job>,
    clock: Cell<u64>,
}

impl Scheduler {
    fn add(&mut self, name: &str, left: u32) {
        let job = Job { name: name.to_string(), left: Cell::new(left), log: RefCell::new(vec![]) };
        if left % 2 == 0 {
            self.jobs.push_front(job);
        } else {
            self.jobs.push_back(job);
        }
    }

    fn turn(&self) -> usize {
        let mut running = 0;
        for job in &self.jobs {
            if job.left.get() == 0 {
                continue;
            }
            job.left.set(job.left.get() - 1);
            self.clock.set(self.clock.get() + 1);
            job.log.borrow_mut().push(self.clock.get());
            running += 1;
        }
        running
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Point {
    x: i32,
    y: i32,
    tag: String,
}

fn total(q: &VecDeque<Cell<i32>>) -> i32 {
    let mut sum = 0;
    for c in q {
        c.set(c.get() + 1);
        sum += c.get();
    }
    sum
}

fn shift(points: &mut VecDeque<Point>, by: i32) {
    for p in points.iter_mut() {
        p.x += by;
        p.tag.push('*');
    }
    for (i, p) in points.iter_mut().enumerate() {
        p.y -= i as i32;
    }
}

fn main() {
    let mut s = Scheduler { jobs: VecDeque::new(), clock: Cell::new(0) };
    for (i, name) in ["scan", "copy", "send", "sort"].iter().enumerate() {
        s.add(name, i as u32 + 1);
    }
    while s.turn() > 0 {}
    for job in s.jobs.iter() {
        println!("{:>5} {} {:?}", job.name, job.left.get(), job.log.borrow());
    }

    let cells: VecDeque<Cell<i32>> = vec![Cell::new(1), Cell::new(2)].into();
    println!("{} {} {:?}", total(&cells), total(&cells), cells);

    let mut points: VecDeque<Point> = VecDeque::new();
    for i in 0..4 {
        points.push_back(Point { x: i, y: i * i, tag: format!("b{i}") });
        points.push_front(Point { x: -i, y: 0, tag: format!("f{i}") });
    }
    shift(&mut points, 10);
    for Point { x, y, tag } in &points {
        print!("{x},{y},{tag} ");
    }
    println!();
    for p in &mut points {
        if p.x == 10 {
            break;
        }
        p.tag.clear();
    }
    let empty = points.iter().filter(|p| p.tag.is_empty()).count();
    println!("{empty} of {}", points.len());

    // One loop in another, and a value that is found and kept.
    let mut far = 0;
    let mut last: Option<&Point> = None;
    for a in &points {
        for b in points.iter() {
            if (a.x - b.x).abs() > far {
                far = (a.x - b.x).abs();
                last = Some(b);
            }
        }
    }
    println!("{far} {last:?}");

    let mut numbers: VecDeque<i64> = (1..=5).collect();
    numbers.rotate_left(2);
    numbers.push_front(100);
    for n in numbers.iter_mut() {
        *n *= 3;
    }
    for (i, n) in numbers.iter().enumerate() {
        print!("{i}:{n} ");
    }
    println!();
    let mut pairs: VecDeque<(String, usize)> = VecDeque::new();
    pairs.push_front(("a".to_string(), 1));
    pairs.push_back(("b".to_string(), 2));
    for (name, n) in pairs.iter_mut() {
        name.push_str("!");
        *n += name.len();
    }
    for (name, n) in &pairs {
        print!("{name}{n} ");
    }
    println!();
    let mut kept = Vec::new();
    for p in points {
        if p.y > 0 {
            kept.push(p);
        }
    }
    println!("{kept:?}");
    let nothing: VecDeque<String> = VecDeque::new();
    for s in &nothing {
        println!("{s}");
    }
}
