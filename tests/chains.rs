//! What gives its values one by one: where such a chain can stand, and what is refused
//! because nothing says that it ends or because something would be gone.

mod common;

use common::{diag_codes, project_from, run_tier};
use graft::check::check_project;

const HEAD: &str = "struct Up { n: i64 }

fn Up::next(self: &mut Up) -> option<i64> {
    self.n += 1;
    some(self.n)
}
";

fn codes(body: &str) -> Vec<String> {
    diag_codes(&format!("{HEAD}\n{body}"))
}

#[test]
fn a_chain_is_used_in_the_function_that_makes_it() {
    for fine in [
        "fn main() { print(Up { n: 0 }.take(3).to_vec()); }",
        "fn main() { let mut it = Up { n: 0 }.map(|x| x * 2); print(it.next().unwrap()); print(it.take(2).to_vec()); }",
        "fn f(n: i64) -> iter<i64> { Up { n }.filter(|x| x % 2 == 0) }\n\nfn main() { print(f(3).take(2).to_vec()); }",
        "fn main() { let mut u = Up { n: 0 }; for x in &mut u { if x == 3 { break; } } print(u.n); }",
    ] {
        assert_eq!(codes(fine), Vec::<String>::new(), "{fine}");
    }
    for wrong in [
        "struct Keeps { it: iter<i64> }",
        "fn f(it: iter<i64>) {}",
        "fn main() { let all = [Up { n: 0 }.take(3)]; }",
        "fn main() { let pair = (Up { n: 0 }.take(3), 1); }",
        "fn f(v: vec<i64>) {}\n\nfn main() { f(Up { n: 0 }.map(|x| x)); }",
        "fn f(n: i64) -> iter<i64> { if n > 0 { return Up { n }.take(1); } Up { n }.take(2) }",
        "fn f(n: i64) -> iter<i64> { f(n).take(1) }",
    ] {
        assert!(!codes(wrong).is_empty(), "accepted: {wrong}");
    }
}

#[test]
fn a_function_that_gives_values_one_by_one_does_not_say_that_it_gives_a_list() {
    let src = format!("{HEAD}\nfn f() -> vec<i64> {{ Up {{ n: 0 }}.map(|x| x + 1) }}\n");
    let project = project_from(&src).expect("it parses");
    let found = check_project(&project);
    let fix = found[0].fix.as_ref().expect("a fix");
    assert!(
        fix.sure && fix.patch[0].with.as_deref() == Some("iter<i64>"),
        "{found:?}"
    );
}

#[test]
fn what_a_chain_goes_through_stays_as_it_is_until_it_is_done() {
    let refused = [
        "let mut v = [1, 2]; let mut it = v.cycle(); v.push(3); print(it.next().unwrap());",
        "let mut v = [1, 2]; for x in v.cycle().take(5) { v.push(x); }",
        "let mut u = Up { n: 0 }; let mut it = u.by_ref().map(|x| x + 1); u.n = 7; print(it.next().unwrap());",
        "let mut k = 1; let mut it = Up { n: 0 }.map(|x| x * k); k = 5; print(it.next().unwrap());",
    ];
    for body in refused {
        assert!(
            !codes(&format!("fn main() {{ {body} }}")).is_empty(),
            "accepted: {body}"
        );
    }
    let fine = "let mut k = 1; let mut it = Up { n: 0 }.map(|x| x * k); print(it.next().unwrap()); k = 5; print(k);";
    assert_eq!(
        codes(&format!("fn main() {{ {fine} }}")),
        Vec::<String>::new()
    );
}

/// Values nobody asked for are freed as well, wherever a chain stops.
#[test]
fn a_chain_that_stops_early_frees_everything() {
    let src = r#"struct Names { n: i64, all: vec<string> }

fn Names::next(self: &mut Names) -> option<string> {
    self.n += 1;
    let name = "name {self.n}";
    self.all.push(name.clone());
    some(name)
}

fn new(n: i64) -> Names { Names { n, all: ["x{n}"] } }

fn work() -> i64 {
    let words = "a bc def ghij".words();
    let mut sum = 0;
    sum += new(0).take(3).map(|s| s + "!").to_vec().len();
    sum += new(1).find(|s| s.ends_with("4")).unwrap().len();
    sum += new(2).filter(|s| s.len() > 6).take(2).join(",").len();
    sum += new(3).take_while(|s| !s.ends_with("6")).len();
    sum += new(4).skip(2).step_by(2).take(2).flat_map(|s| s.split(" ")).to_vec().len();
    sum += new(5).flat_map(|s| s.split(" ")).take(3).to_vec().len();
    sum += new(6).zip(words).map(|(a, b)| a + b).to_vec().len();
    sum += words.zip(new(7)).skip(1).first().unwrap().0.len();
    sum += words.cycle().chain(new(8)).take(9).to_vec().len();
    sum += new(9).scan("", |all, s| { all.push('x'); if len(all) > 3 { none } else { some(s + all) } }).to_vec().len();
    let mut it = new(10).peekable();
    sum += it.peek().unwrap().len();
    if let some(s) = it.next_if(|s| s.len() > 1) { sum += s.len(); }
    for i, s in new(11) { if i == 2 { break; } if i == 0 { continue; } sum += s.len(); }
    sum += new(12).position(|s| s == "name 14").unwrap();
    sum += to_i64(new(13).any(|s| s.len() == 7));
    let mut n = 0;
    let made = words.map(|w| { n += 1; "{w}{n}" }).find(|w| w.len() == 3);
    sum + made.unwrap().len() + n
}

fn main() {
    let first = work();
    let before = heap_live();
    for _ in 0..3 { assert_eq(work(), first); }
    print(heap_live() - before, first);
}
"#;
    let ran = [false, true].map(|release| run_tier(src, release));
    for r in &ran {
        assert!(r.out.starts_with("0 "), "{} {}", r.out, r.err);
        assert_eq!(r.out, ran[0].out);
    }
}

/// Rust calls all functions of a chain for one value after the other. What the library does with
/// a whole list at once is refused where that would show.
#[test]
fn a_chain_whose_functions_show_their_order_keeps_it_or_is_refused() {
    let show = "fn show(x: i32) -> i32 uses io { println!(\"{x}\"); x }\n";
    let main = |body: &str| format!("{show}fn main() uses io {{ let v = vec![5, 3, 8]; {body} }}");
    for wrong in [
        "println!(\"{:?}\", v.iter().map(|x| show(*x)).rev().collect::<Vec<_>>());",
        "println!(\"{:?}\", v.iter().map(|x| show(*x)).max_by_key(|x| show(*x)));",
        "println!(\"{:?}\", v.iter().map(|x| show(*x)).reduce(|a, b| show(a + b)));",
        "println!(\"{:?}\", v.iter().filter(|x| show(**x) > 3).next_back());",
    ] {
        assert_eq!(diag_codes(&main(wrong)), ["E0408"], "{wrong}");
    }
    for fine in [
        "println!(\"{:?}\", v.iter().map(|x| *x + 1).rev().max_by_key(|x| show(*x)));",
        "println!(\"{:?}\", v.iter().rev().map(|x| show(*x)).max_by_key(|x| *x));",
        "println!(\"{:?}\", v.iter().map(|x| show(*x)).collect::<Vec<_>>().iter().rev().max());",
        "let all: Vec<i32> = v.iter().map(|x| show(*x)).collect(); println!(\"{:?}\", all.iter().rev().max_by_key(|x| show(**x)));",
    ] {
        assert_eq!(diag_codes(&main(fine)), Vec::<String>::new(), "{fine}");
    }
}

/// Rust lends the elements that these functions give. Here they are copies, so what is changed in
/// a `Cell` of one would be lost.
#[test]
fn what_is_changed_in_a_copy_of_an_element_is_refused() {
    let head = "use std::cell::Cell; use std::collections::VecDeque;
struct Mark { id: i32, hits: Cell<i32> }
impl Mark {
    fn new(id: i32) -> Mark { Mark { id, hits: Cell::new(0) } }
    fn hit(&self) -> i32 { self.hits.set(self.hits.get() + 1); self.hits.get() }
}
fn best(all: &[Mark]) -> &Mark { let b = all.iter().max_by_key(|m| m.id).unwrap(); b }
struct Marks { all: Vec<Mark> }
impl Marks { fn find(&self, id: i32) -> Option<&Mark> { self.all.iter().find(|m| m.id == id) } }
trait Hit { fn strike(&self); }
impl Hit for Mark { fn strike(&self) { self.hit(); } }
fn strike(m: &Mark) { m.hit(); }
fn each(all: &[Mark], f: impl Fn(&Mark)) { for m in all.iter().rev() { f(m); } }
fn count(all: &Cell<i32>, m: &Mark) { all.set(all.get() + m.hits.get()); }
";
    let body = |body: &str| {
        format!("{head}fn main() {{ let v: Vec<Mark> = (1..5).map(Mark::new).collect(); {body} println!(\"{{:?}}\", v.iter().map(|m| m.hits.get()).collect::<Vec<_>>()); }}")
    };
    let wrong = [
        "for m in v.iter().rev() { m.hit(); }",
        "for m in v.iter().filter(|m| m.id > 2) { m.hits.set(9); }",
        "for (i, m) in v.iter().enumerate().skip(1) { if i > 1 { m.hit(); } }",
        "v.iter().skip(1).for_each(|m| { m.hit(); });",
        "println!(\"{}\", v.iter().skip(1).any(|m| m.hit() == 1));",
        "println!(\"{:?}\", v.iter().filter(|m| m.hit() > 0).map(|m| m.hit()).next());",
        "if let Some(m) = v.first() { m.hit(); }",
        "println!(\"{:?}\", v.first().map(|m| m.hit()));",
        "v.last().unwrap().hit();",
        "let big: Vec<&Mark> = v.iter().filter(|m| m.id > 2).collect(); big[0].hit();",
        "let part = &v[1..]; part[0].hit();",
        "best(&v).hit();",
        "let all = Marks { all: vec![Mark::new(1)] }; if let Some(m) = all.find(1) { m.hit(); } println!(\"{}\", all.all[0].hits.get());",
        "let all: Vec<Box<dyn Hit>> = vec![Box::new(Mark::new(1))]; for m in all.iter().rev() { m.strike(); } println!(\"{}\", all.len());",
        // The copy gets a name in some other way.
        "let Some(m) = v.first() else { return }; m.hit();",
        "let m = match v.first() { Some(m) => m, None => return }; m.hit();",
        "let m = if let Some(m) = v.get(1) { m } else { return }; m.hit();",
        "let m = { let a = v.first(); a.unwrap() }; m.hit();",
        "let m = loop { if let Some(m) = v.last() { break m; } }; m.hit();",
        // It goes through something that is made of it.
        "if let (Some(a), Some(b)) = (v.first(), v.last()) { a.hits.set(b.hits.get() + 1); }",
        "let (m, n) = (v.first().unwrap(), 5); m.hits.set(n);",
        "for m in [v.first().unwrap(), v.last().unwrap()] { m.hit(); }",
        "for m in vec![v.first().unwrap()] { m.hit(); }",
        "let mut some = vec![]; some.push(v.first().unwrap()); some[0].hit();",
        "let pair = (v.first().unwrap(), 1); pair.0.hit();",
        "if let [_, rest @ ..] = &v[..] { rest[0].hit(); }",
        // The function that changes it is a value.
        "v.iter().rev().for_each(strike);",
        "let change = |m: &Mark| { m.hit(); }; change(v.last().unwrap());",
        "each(&v, |m| { m.hit(); });",
        // Elements of a deque are put into a list for a function of lists.
        "let q: VecDeque<Mark> = (1..3).map(Mark::new).collect(); q.iter().for_each(|m| { m.hit(); }); println!(\"{}\", q[0].hits.get());",
        // Another copy of the same element is looked at afterwards.
        "let m = v.last().unwrap(); let n = v.last().unwrap(); m.hit(); println!(\"{}\", n.hits.get());",
        "for _ in 0..2 { v.iter().rev().next().unwrap().hit(); }",
    ];
    for wrong in wrong {
        assert_eq!(diag_codes(&body(wrong)), ["E0408"], "{wrong}");
    }
    let fine = [
        "for m in &v { m.hit(); }",
        "let q: VecDeque<Mark> = (1..3).map(Mark::new).collect(); for m in &q { m.hit(); } println!(\"{}\", q[0].hits.get());",
        "for (i, m) in v.iter().enumerate() { if i > 1 { m.hit(); } }",
        "v.iter().for_each(|m| { m.hit(); });",
        "v[2].hit(); let m = &v[1]; m.hit();",
        "println!(\"{}\", v.iter().filter(|m| m.hits.get() == 0).map(|m| m.id).sum::<i32>());",
        "println!(\"{:?}\", v.iter().filter(|m| m.hit() > 0).map(|m| m.id).next());",
        "let r: Vec<std::rc::Rc<Mark>> = vec![std::rc::Rc::new(Mark::new(1))]; r.last().unwrap().hit(); for m in r.iter().rev() { m.hit(); }",
        "let mut own = vec![Mark::new(7)]; let m = own.pop().unwrap(); m.hit();",
        // Nobody can look at what it was copied from any more.
        "let own: Vec<Mark> = (1..4).map(Mark::new).collect(); let moved: Vec<Mark> = own.into_iter().rev().collect(); for m in &moved { m.hit(); } moved[0].hit();",
        "let own: Vec<Mark> = (1..4).map(Mark::new).collect(); own.into_iter().next().unwrap().hit();",
        "let q: VecDeque<Mark> = (1..3).map(Mark::new).collect(); q[0].hit(); for m in q { m.hit(); }",
        // The function changes something else.
        "let all = Cell::new(0); for m in v.iter().rev() { count(&all, m); } if let Some(m) = v.first() { count(&all, m); }",
        "let all = Cell::new(0); each(&v[..2], |m| { all.set(m.id); }); println!(\"{}\", all.get());",
        "let sum = v.iter().rev().fold(Mark::new(0), |sum, m| { sum.hits.set(sum.hits.get() + m.id); sum }); println!(\"{}\", sum.hits.get());",
        "let r: Vec<std::rc::Rc<Mark>> = vec![std::rc::Rc::new(Mark::new(1))]; let by: std::collections::HashMap<i32, std::rc::Rc<Mark>> = r.iter().map(|m| (m.id, m.clone())).collect(); by[&1].hit(); by.get(&1).unwrap().hit(); if let Some(m) = by.get(&1) { m.hits.set(3); } for m in by.values() { m.hit(); }",
    ];
    for fine in fine {
        assert_eq!(diag_codes(&body(fine)), Vec::<String>::new(), "{fine}");
    }
}

/// What a function does with what it gets is looked for once, however many ways lead there.
#[test]
fn a_function_with_many_arms_is_checked_at_once() {
    let arms = |arm: &dyn Fn(usize) -> String| (0..200).map(arm).collect::<String>();
    let numbers = arms(&|i| format!("{i} => price.max({i}), "));
    let rows = arms(&|i| format!("{i} => best.filter(|b| b.kind > {i}), "));
    let program = format!(
        "use std::cell::Cell;
struct Row {{ kind: i64, seen: Cell<i64> }}
impl Row {{ fn add(&self, n: i64) {{ self.seen.set(self.seen.get() + n); }} }}
fn price_of(r: &Row, price: i64) -> i64 {{
    let price = match r.kind {{ {numbers}_ => price }};
    price
}}
fn best_of(all: &[Row]) -> Option<&Row> {{
    let best = all.first();
    let best = match all.len() {{ {rows}_ => best }};
    best
}}
fn main() {{
    let r = Row {{ kind: 1, seen: Cell::new(0) }};
    r.add(price_of(&r, 40));
    println!(\"{{}} {{}}\", r.seen.get(), best_of(&[r]).is_some());
}}
"
    );
    let start = std::time::Instant::now();
    assert_eq!(diag_codes(&program), Vec::<String>::new());
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}

/// `cycle` keeps what the functions before it gave in the first round, and Rust calls them again.
#[test]
fn a_lambda_that_shows_is_not_called_again_by_cycle() {
    let say = "fn main() { let v = [1, 2]; let r: Vec<i32> = v.iter().map(|x| { println!(\"{x}\"); x * 2 }).cycle().take(3).collect(); println!(\"{r:?}\"); }";
    assert_eq!(diag_codes(say), ["E0408"]);
    let quiet = "fn main() { let v = [1, 2]; let r: Vec<i32> = v.iter().map(|x| x * 2).cycle().take(3).collect(); println!(\"{r:?}\"); }";
    assert_eq!(diag_codes(quiet), Vec::<String>::new());
}

/// A list is made of what stands before `peekable`, and of what the lambda of a `flat_map` gives.
#[test]
fn what_shows_is_not_called_too_early() {
    let body = |body: &str| format!("fn main() {{ let v = [1, 2, 3]; {body} }}");
    let wrong = [
        "let mut it = v.iter().map(|x| { println!(\"{x}\"); x * 2 }).peekable(); println!(\"{:?}\", it.peek());",
        "let r: Vec<i32> = v.iter().flat_map(|x| (0..*x).map(|y| { println!(\"{y}\"); y })).take(2).collect(); println!(\"{r:?}\");",
        "let r: Vec<i32> = v.iter().flat_map(|x| (0..*x).map(|y| { println!(\"{y}\"); y })).map(|z| { println!(\"{z}\"); z }).collect(); println!(\"{r:?}\");",
    ];
    for wrong in wrong {
        assert_eq!(diag_codes(&body(wrong)), ["E0408"], "{wrong}");
    }
    let fine = [
        "let mut it = v.iter().map(|x| x * 2).peekable(); println!(\"{:?}\", it.peek());",
        "let r: Vec<i32> = v.iter().flat_map(|x| (0..*x).map(|y| { println!(\"{y}\"); y })).collect(); println!(\"{r:?}\");",
        "let r: Vec<i32> = v.iter().flat_map(|x| { println!(\"{x}\"); vec![*x, 0] }).take(2).collect(); println!(\"{r:?}\");",
    ];
    for fine in fine {
        assert_eq!(diag_codes(&body(fine)), Vec::<String>::new(), "{fine}");
    }
}
