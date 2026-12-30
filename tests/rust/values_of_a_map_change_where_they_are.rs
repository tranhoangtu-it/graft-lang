// What changes although it is only lent stays changed where it lies in a map: in a loop over its
// values, and in an entry that is changed or made.
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

#[derive(Debug, Default)]
struct Page {
    title: String,
    hits: Cell<u32>,
    notes: RefCell<Vec<String>>,
}

struct Site {
    pages: BTreeMap<String, Page>,
    total: Cell<u32>,
}

impl Site {
    fn add(&mut self, path: &str) {
        let page = Page { title: path.to_uppercase(), ..Default::default() };
        self.pages.insert(path.to_string(), page);
    }
    fn hit_all(&self) {
        for page in self.pages.values() {
            page.hits.set(page.hits.get() + 1);
            page.notes.borrow_mut().push(format!("{}#{}", page.title, page.hits.get()));
            self.total.set(self.total.get() + 1);
        }
    }
    fn best(&self) -> Option<&str> {
        let mut best = None;
        let mut most = 0;
        for page in self.pages.values() {
            if page.hits.get() > most {
                most = page.hits.get();
                best = Some(page.title.as_str());
            }
        }
        best
    }
}

struct Table {
    rows: Vec<i32>,
    asked: Cell<u8>,
}

impl Table {
    fn sum(&self) -> i32 {
        self.asked.set(self.asked.get() + 1);
        self.rows.iter().sum()
    }
}

fn main() {
    let mut site = Site { pages: BTreeMap::new(), total: Cell::new(0) };
    for path in ["a", "b", "c"] {
        site.add(path);
    }
    site.hit_all();
    site.pages["b"].hits.set(10);
    site.hit_all();
    for (path, page) in &site.pages {
        println!("{path} {} {:?}", page.hits.get(), page.notes.borrow());
    }
    println!("{:?} {}", site.best(), site.total.get());

    let shared: Rc<RefCell<BTreeMap<u8, Cell<i32>>>> = Rc::new(RefCell::new(BTreeMap::new()));
    for i in 0..3 {
        shared.borrow_mut().insert(i, Cell::new(i32::from(i)));
    }
    for c in shared.borrow().values() {
        c.set(c.get() * 5 + 1);
    }
    println!("{shared:?}");

    let mut counts: HashMap<&str, i32> = HashMap::from([("a", 2)]);
    counts.entry("a").and_modify(|n| *n *= 2).and_modify(|n| *n += 1).or_insert(9);
    counts.entry("b").and_modify(|n| *n *= 2).and_modify(|n| *n += 1).or_insert(9);
    *counts.entry("b").and_modify(|n| *n += 100).or_default() -= 1;
    let c = *counts.entry("c").and_modify(|n| *n += 1).or_insert_with(|| 4);
    println!("{} {} {c} {}", counts["a"], counts["b"], counts.len());

    let mut names: BTreeMap<u8, Vec<String>> = BTreeMap::new();
    names.entry(1).and_modify(|l| l.clear()).or_default().push("x".to_string());
    names.entry(1).and_modify(|l| l.push("y".to_string())).or_default().push("z".to_string());
    println!("{names:?}");
    let mut deep: HashMap<&str, HashMap<u32, i32>> = HashMap::new();
    let first = *deep.entry("z").or_default().entry(1).or_insert(7);
    println!("{first} {deep:?}");
    let table = Table { rows: vec![1, 2, 3], asked: Cell::new(0) };
    println!("{} {} {}", table.sum(), table.sum(), table.asked.get());
}
