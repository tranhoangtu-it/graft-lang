use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Mutex;

struct Noisy {
    name: String,
    size: i64,
}

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.name);
    }
}

trait Shape {
    fn area(&self) -> i64;
}
struct Square(i64);
struct Flat(i64, i64);
impl Shape for Square {
    fn area(&self) -> i64 {
        self.0 * self.0
    }
}
impl Shape for Flat {
    fn area(&self) -> i64 {
        self.0 * self.1
    }
}

fn say(x: i64) -> i64 {
    println!("say {x}");
    x
}

#[derive(Clone, Debug, PartialEq)]
struct Row {
    a: i64,
    b: i64,
    c: String,
}

#[derive(Clone, Copy, Debug)]
struct Wide {
    a: i64,
    b: i64,
    c: i64,
}

fn main() {
    let all = vec![
        Noisy { name: "a".to_string(), size: 1 },
        Noisy { name: "b".to_string(), size: 2 },
        Noisy { name: "c".to_string(), size: 3 },
    ];
    let first = all.iter().map(|d| say(d.size)).find(|s| *s > 1);
    println!("{first:?}");
    let any = all.iter().map(|d| say(d.size)).any(|s| s == 1);
    println!("{any}");
    let two: Vec<i64> = all.iter().map(|d| say(d.size)).take(2).collect();
    println!("{two:?}");
    let named: Vec<String> = all.iter().filter(|d| say(d.size) != 2).map(|d| d.name.clone()).take(1).collect();
    println!("{named:?}");
    let at = all.iter().enumerate().filter(|(i, d)| say(d.size) > *i as i64).map(|(i, d)| i as i64 + d.size).nth(1);
    println!("{at:?}");
    let zipped = all.iter().zip(all.iter().skip(1)).map(|(a, b)| say(a.size * b.size)).find(|x| *x > 3);
    println!("{zipped:?}");
    let locks = vec![Mutex::new(1), Mutex::new(5), Mutex::new(7)];
    let big = locks.iter().map(|m| say(*m.lock().unwrap())).find(|x| *x > 2);
    println!("{big:?}");
    let shapes: Vec<Box<dyn Shape>> = vec![Box::new(Square(2)), Box::new(Flat(2, 5)), Box::new(Square(4))];
    let area = shapes.iter().map(|s| say(s.area())).find(|a| *a > 5);
    println!("{area:?}");
    let sum = shapes.iter().skip_while(|s| say(s.area()) < 10).map(|s| s.area()).take(1).fold(0, |a, b| a + say(b));
    println!("{sum}");
    let rows = vec![
        Row { a: 1, b: 2, c: "x".to_string() },
        Row { a: 3, b: 4, c: "y".to_string() },
        Row { a: 5, b: 6, c: "z".to_string() },
    ];
    let r = rows.iter().filter(|r| say(r.a) > 1).find(|r| say(r.b) > 4);
    println!("{r:?}");
    let r = rows.iter().filter(|r| say(r.a) > 1).nth(1);
    println!("{r:?}");
    let r: Vec<&Row> = rows.iter().filter(|r| say(r.a) > 1).take(1).collect();
    println!("{r:?}");
    let r = rows.iter().chain(rows.iter()).filter(|r| say(r.a) > 4).map(|r| r.c.len()).take(2).sum::<usize>();
    println!("{r}");
    let r = rows.iter().step_by(2).inspect(|r| println!("saw {}", r.c)).map(|r| say(r.b)).collect::<Vec<_>>();
    println!("{r:?}");
    let r = rows.iter().cycle().filter(|r| say(r.a) != 3).map(|r| r.c.clone()).take(4).collect::<String>();
    println!("{r}");
    let wide = [Wide { a: 1, b: 2, c: 3 }, Wide { a: 4, b: 5, c: 6 }, Wide { a: 7, b: 8, c: 9 }];
    let r = wide.iter().filter(|w| say(w.a) > 1).map(|w| w.b + w.c).take(1).collect::<Vec<_>>();
    println!("{r:?}");
    let r = wide.iter().filter(|w| say(w.a) > 1).find(|w| say(w.b) > 5);
    println!("{r:?}");
    let shared = vec![Rc::new(RefCell::new(1)), Rc::new(RefCell::new(2))];
    let r = shared.iter().map(|s| { *s.borrow_mut() += 10; say(*s.borrow()) }).find(|x| *x > 11);
    println!("{r:?} {:?} {}", shared, Rc::strong_count(&shared[0]));
    let texts = ["one", "two", "three", "four"].map(|s| s.to_string());
    let r = texts.iter().filter(|t| say(t.len() as i64) > 3).map(|t| t.to_uppercase()).next();
    println!("{r:?}");
    let r = texts.iter().filter(|t| say(t.len() as i64) == 3).any(|t| say(t.len() as i64) == 4);
    println!("{r}");
    let r = texts.iter().map(|t| t.as_str()).filter(|t| say(t.len() as i64) == 3).position(|t| t == "two");
    println!("{r:?}");
    for t in texts.iter().filter(|t| say(t.len() as i64) != 3).take(1) {
        println!("in the loop {t}");
    }
    let r = texts.iter().flat_map(|t| { say(t.len() as i64); t.chars() }).take(4).collect::<String>();
    println!("{r}");
    let nested = vec![vec![1, 2], vec![], vec![3]];
    let r = nested.iter().filter(|v| say(v.len() as i64) != 1).flatten().map(|x| say(*x)).take(1).count();
    println!("{r}");
    println!("end");
}
