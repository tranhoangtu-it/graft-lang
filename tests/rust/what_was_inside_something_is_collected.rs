// `collect` makes a list of whatever was inside of something: a range out of an option, a set
// behind a `RefCell`, what an `if` gives, or what a method of the program returns.
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::{Range, RangeInclusive};

fn set() -> BTreeSet<i32> {
    [3, 1].into_iter().collect()
}

fn some_range(n: i32) -> Option<Range<i32>> {
    if n > 0 {
        Some(0..n)
    } else {
        None
    }
}

struct Page {
    lines: Vec<Range<usize>>,
    marks: BTreeSet<i32>,
    pages: RangeInclusive<u8>,
}

impl Page {
    fn line(&self, i: usize) -> Range<usize> {
        self.lines[i].clone()
    }

    fn marks(&self) -> &BTreeSet<i32> {
        &self.marks
    }

    fn found(&self) -> Option<Range<usize>> {
        self.lines.first().cloned()
    }
}

fn first_numbers(n: i32) -> Option<Vec<i32>> {
    println!("{:?}", some_range(n)?.collect::<Vec<_>>());
    let all: Vec<i32> = some_range(n)?.collect();
    Some(all)
}

fn main() {
    println!("{:?}", some_range(2).unwrap().collect::<Vec<_>>());
    println!("{:?}", some_range(0).unwrap_or(5..7).collect::<Vec<_>>());
    println!("{:?}", some_range(0).unwrap_or_else(|| 5..8).collect::<Vec<_>>());
    println!("{:?}", some_range(3).map(|r| r.collect::<Vec<_>>()));
    println!("{:?} {:?}", first_numbers(2), first_numbers(0));

    let is_long = set().len() > 1;
    println!("{:?}", (if is_long { 0..2 } else { 3..5 }).collect::<Vec<_>>());
    let picked: Vec<i32> = match is_long {
        true => 1..3,
        false => 2..4,
    }
    .collect();
    println!("{:?}", picked);

    let shared = RefCell::new(set());
    println!("{:?}", shared.borrow().iter().collect::<Vec<_>>());
    println!("{:?}", shared.borrow().iter().cloned().collect::<Vec<_>>());
    shared.borrow_mut().insert(2);
    println!("{:?} {:?}", shared.borrow().iter().collect::<Vec<_>>(), shared.borrow());
    let queue = RefCell::new(VecDeque::from(vec![3, 1]));
    println!("{:?}", queue.borrow().iter().collect::<Vec<_>>());

    let mut by_kind: BTreeMap<u8, BTreeSet<i32>> = BTreeMap::new();
    println!("{:?}", by_kind.entry(1).or_default().iter().collect::<Vec<_>>());
    println!("{:?}", by_kind.entry(1).or_insert(set()).iter().collect::<Vec<_>>());
    println!("{:?}", by_kind.entry(2).or_insert(set()).iter().collect::<Vec<_>>());
    println!("{:?}", by_kind.remove(&2).unwrap().into_iter().collect::<Vec<_>>());

    let page = Page {
        lines: vec![1..3, 4..5],
        marks: set(),
        pages: 2..=4,
    };
    println!("{:?} {:?}", page.line(0), page.line(0).collect::<Vec<_>>());
    println!("{:?} {:?}", page.marks(), page.marks().iter().collect::<Vec<_>>());
    println!("{:?} {:?}", page.pages, page.pages.clone().collect::<Vec<_>>());
    println!("{:?}", page.found().unwrap().collect::<Vec<_>>());
    println!("{:?}", page.lines[1].clone().collect::<Vec<_>>());
    let each = page.lines.iter().map(|r| r.clone().rev().collect::<Vec<_>>());
    println!("{:?}", each.collect::<Vec<_>>());
}
