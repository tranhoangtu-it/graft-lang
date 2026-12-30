//! Traits, values of a type that is known only when the program runs (`dyn Shape`), and type
//! parameters that have to have a trait.

mod common;

use common::{diag_codes, project_from, run_everywhere};
use graft::check;
use graft::parser::parse_file;
use graft::printer::print_file;

/// A trait with two types: one that owns something and one that does not.
const SHAPES: &str = "\
trait Shape { fn area(&self) -> f64; fn grow(&mut self); fn end(self: Box<Self>) -> String; }
struct Dot { size: f64 }
struct Text { is: String, more: Vec<String> }
impl Shape for Dot {
    fn area(&self) -> f64 { self.size }
    fn grow(&mut self) { self.size += 1.0; }
    fn end(self: Box<Self>) -> String { format!(\"dot {}\", self.size) }
}
impl Shape for Text {
    fn area(&self) -> f64 { self.is.len() as f64 }
    fn grow(&mut self) { self.is.push('x'); self.more.push(self.is.clone()); }
    fn end(self: Box<Self>) -> String { self.is }
}
fn dot(n: i64) -> Box<dyn Shape> { Box::new(Dot { size: n as f64 }) }
fn text(n: i64) -> Box<dyn Shape> { Box::new(Text { is: \"ab\".repeat(n), more: vec![] }) }
fn maybe(n: i64) -> Option<Box<dyn Shape>> { if n > 0 { Some(text(n)) } else { None } }
";

fn messages(src: &str) -> Vec<String> {
    let project = project_from(src).unwrap_or_else(|d| panic!("{}", d.to_human()));
    let found = check::check_project(&project).into_iter();
    found
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect()
}

/// Every value is freed once, by its own type, whatever happens to it.
#[test]
fn nothing_is_left_behind_and_nothing_is_freed_twice() {
    let ways = [
        // dropped at the end of the scope, in every place that can hold one
        "let a = dot(1); let b = text(1); print(a.area() + b.area());",
        "let v = [dot(1), text(2), text(3)]; for s in &v { print(s.area()); }",
        "let v = [dot(1), text(2), text(3)]; for s in v { print(s.end()); }",
        "let mut v = [dot(1), text(2)]; for s in &mut v { s.grow(); } print(v[1].area());",
        "let o = maybe(2); if let some(s) = &o { print(s.area()); }",
        "let o = maybe(2); if let some(s) = o { print(s.end()); } print(maybe(0).is_none());",
        // overwritten, moved out, taken, put back
        "let mut a = text(3); a = dot(2); a = text(1); print(a.area());",
        "let mut v = [text(1), text(2)]; v[0] = dot(5); v[1] = text(4); print(v[0].area(), v[1].area());",
        "let mut v = [text(1), text(2), dot(1)]; let s = v.remove(1); let l = v.pop(); print(s.area(), l.is_some(), v.len()); v.clear();",
        "let mut v = [text(1), text(2), dot(1)]; v.swap(0, 2); v.truncate(1); v.push(text(9)); v.insert(0, dot(3)); print(v.len(), v[2].area());",
        "let mut o = maybe(3); let s = take(&mut o); print(o.is_none()); if let some(s) = s { o = some(s); } print(o.is_some());",
        "let mut a = text(2); let b = replace(&mut a, dot(1)); print(a.area(), b.area()); let mut c = b; exchange(&mut a, &mut c); print(a.area(), c.area());",
        // copies are values of their own
        "let a = text(2); let mut b = a.clone(); b.grow(); print(a.area(), b.area()); let mut c = dot(1).clone(); c.grow(); print(c.area());",
        "let v = [dot(1), text(2)]; let w = v.clone(); let big = w.filter(|s| s.area() > 1.0); print(v.len(), w.len(), big.len());",
        // in a map, a struct and a tuple
        "let mut m: map<string, dyn Shape> = new_map(); m[\"a\"] = text(1); m[\"a\"] = dot(7); m.insert(\"b\", text(2)); if let some(s) = m.get(\"b\") { print(s.area()); } print(m.remove(\"a\").is_some(), m.len());",
        "let mut h = Holder { one: text(1), list: [dot(1)], maybe: maybe(2) }; h.one = text(5); h.list.push(text(1)); h.maybe = none; h.one.grow(); print(h.one.area(), h.list.len());",
        "let (a, b) = (text(1), dot(2)); let pair = (b, a); print(pair.0.area(), pair.1.area());",
        // only lent, from a value whose type is known
        "let mut t = Text { is: \"q\".to_string(), more: [] }; let mut d = Dot { size: 0.5 }; twice(&mut t); twice(&mut d); print(t.is, t.more, d.size, look(&t) + look(&d));",
        "let mut d = Dot { size: 1.0 }; for i in 0..3 { let s: &mut dyn Shape = &mut d; s.grow(); if i == 1 { continue; } s.grow(); } print(d.size);",
        // a way out in the middle
        "for n in 0..4 { print(early(n)); }",
        "for n in [2, 0] { print(asked(n).is_some()); }",
        "let v = (1..4).map(|n| if n % 2 == 0 { dot(n) } else { text(n) }); print(v.map(|s| s.area()));",
        "let s = loop { let t = text(2); if t.area() > 1.0 { break t; } }; print(s.end());",
        // made for the call
        "print(look(&Text { is: \"abc\".to_string(), more: [\"d\".to_string()] })); print(look(&dot(3)) + look(&text(2)));",
        // of a trait that builds on another one
        "let n: dyn Named = Text { is: \"q\".to_string(), more: [] }; print(n.name(), look(&n)); let mut s: dyn Shape = n; s.grow(); print(s.area());",
        "let mut v: vec<dyn Named> = [Text { is: \"a\".to_string(), more: [] }, Text { is: \"bc\".to_string(), more: [] }]; twice(&mut v[0]); let w: vec<dyn Shape> = v.map(|n| clone(n) as dyn Shape); print(w.map(|s| s.area()), v.len());",
    ];
    let helpers = "\
trait Named: Shape { fn name(self: &Self) -> string; }
fn Text::name(self: &Text) -> string { \"<{self.is}>\" }
struct Holder { one: dyn Shape, list: vec<dyn Shape>, maybe: option<dyn Shape> }
fn twice(s: &mut dyn Shape) { s.grow(); s.grow(); }
fn look(s: &dyn Shape) -> f64 { s.area() }
fn early(n: i64) -> f64 { let a = text(n); let v = [dot(n), text(1)]; if n == 1 { return a.area(); } for s in v { if s.area() == 2.0 { return s.area() + 10.0; } } a.area() }
fn asked(n: i64) -> option<string> { let mut kept = [text(1)]; kept.push(maybe(n)?); let last = kept.pop()?; some(last.end()) }
";
    let mut functions = String::new();
    let mut main = String::from("fn main() uses io {\n");
    for (i, way) in ways.iter().enumerate() {
        functions.push_str(&format!("fn way{i}() uses io {{ {way} }}\n"));
        // What the program keeps for itself is there after the first time.
        main.push_str(&format!(
            "way{i}(); let before = heap_live(); way{i}(); print(\"way {i} leaves {{heap_live() - before}}\");\n"
        ));
    }
    let src = format!("{SHAPES}{helpers}{functions}{main}}}\n");
    assert_eq!(messages(&src), Vec::<String>::new());
    let all = run_everywhere("objects", &src, "");
    assert!(!all.is_empty());
    for ran in &all {
        assert_eq!((ran.err.as_str(), ran.code), ("", 0));
        assert_eq!(ran, &all[0], "every way to build it gives the same");
        let left: Vec<&str> = ran
            .out
            .lines()
            .filter(|l| l.starts_with("way ") && !l.ends_with(" 0"))
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }
    let count = all[0].out.lines().filter(|l| l.starts_with("way ")).count();
    assert_eq!(count, ways.len());
}

#[test]
fn a_type_without_what_a_trait_asks_for_is_refused() {
    let of = |code: &str| messages(&format!("{SHAPES}{code}\nfn main() {{}}\n"));
    let cases = [
        // Which functions are missing, and where to write them.
        (
            "struct Q; fn f(s: &dyn Shape) {} fn g() { f(&Q); }",
            "E0514: `Q` does not have the trait `Shape`: it has no `area`, `grow` and `end`; write it in `impl Shape for Q { .. }`",
        ),
        (
            "struct Q; impl Shape for Q { fn area(&self) -> i64 { 1 } fn grow(&mut self) {} fn end(self: Box<Self>) -> String { \"\".to_string() } } fn g() -> Box<dyn Shape> { Box::new(Q) }",
            "E0514: `Q::area` is a `fn(&Q) -> i64`, and the trait `Shape` asks for a `fn(&Q) -> f64`",
        ),
        (
            "fn f<T: Shape>(t: T) -> f64 { t.area() } fn g() -> f64 { f(5) }",
            "E0514: `i64` does not have the trait `Shape`: it has no `area`, `grow` and `end`; write it in `impl Shape for i64 { .. }`",
        ),
        (
            "fn f<T: Shape>(t: &T) -> f64 { t.area() } fn g<T>(t: &T) -> f64 { f(t) }",
            "E0514: nothing says that `T` has the trait `Shape`; write `T: Shape` where the type parameter is declared",
        ),
        // Traits that are not there.
        (
            "fn f(s: &dyn Shap) {}",
            "E0504: unknown trait `Shap`; did you mean `Shape`?",
        ),
        (
            "fn f(s: &dyn Dot) {}",
            "E0504: unknown trait `Dot`; `Dot` is a type and stands without `dyn`",
        ),
        (
            "fn f<T: Drawable>(t: T) {}",
            "E0504: unknown trait `Drawable`",
        ),
        (
            "fn f(s: &dyn Shape<i64>) {}",
            "E0505: trait `Shape` takes 0 type argument(s), found 1",
        ),
        // One of another type has no room where a value of a known type lies.
        (
            "fn f(s: &mut dyn Shape) { s = dot(1); }",
            "E0406: a `&mut dyn` can stand for a value of a type that whoever lent it knows, so none of another type can take its place; give the new one back, or keep it in a struct or an `option` and change that",
        ),
        (
            "fn g() { let mut d = Dot { size: 1.0 }; let mut e = dot(1); exchange(&mut e, &mut d); }",
            "E0406: a `&mut dyn` can stand for a value of a type that whoever lent it knows, so none of another type can take its place; give the new one back, or keep it in a struct or an `option` and change that",
        ),
        // Nobody knows whether two are of one type.
        (
            "fn f(a: &dyn Shape, b: &dyn Shape) -> bool { a == b }",
            "E0201: a `dyn Shape` cannot be compared, since the types of two can differ; compare what a function of the trait gives",
        ),
        (
            "fn f(v: &mut vec<dyn Shape>) { v.sort(); }",
            "E0201: values of type `dyn Shape` cannot be compared, since the types of two can differ; go by what a function of the trait gives, as in `sort_by_key(|x| x.name())`",
        ),
        (
            "fn f(a: &dyn Shape) -> string { to_string(a) }",
            "E0207: a `dyn Shape` cannot be printed, since its trait does not say so; declare `trait Shape: Display` or `trait Shape: Debug`",
        ),
    ];
    for (code, message) in cases {
        assert_eq!(of(code), [message], "{code}");
    }
}

#[test]
fn what_needs_the_type_of_a_value_is_not_called_on_one_without() {
    let of = |call: &str| {
        messages(&format!(
            "trait Own {{ fn new() -> Self; fn same(&self, other: &Self) -> bool; fn with<T>(&self, t: T) -> T; fn two(&self) -> Self; fn plain(&self) -> i32; }}\n\
             fn f(o: &dyn Own) {{ {call} }}\nfn main() {{}}\n"
        ))
    };
    assert_eq!(
        of("let n = o.plain(); assert(n > 0);"),
        Vec::<String>::new()
    );
    let rest = "so it cannot be called on a `dyn Own`, whose type is not known; only a function that takes `&self`, `&mut self` or `self` and otherwise types that are written out can";
    for (call, why) in [
        ("let x = o.same(o);", "`same` takes or gives a `Self`"),
        ("let x = o.two();", "`two` takes or gives a `Self`"),
        (
            "let x = o.with(1);",
            "`with` has type parameters of its own",
        ),
    ] {
        assert_eq!(of(call), [format!("E0515: {why}, {rest}")], "{call}");
    }
}

/// A lambda looks at the variables around it, so nothing may keep it, and through a trait
/// nobody sees whether something does.
#[test]
fn a_lambda_that_is_kept_has_copies_and_changes_nothing_around_it() {
    let of = |code: &str| {
        let bus = "trait Bus { fn on(&mut self, f: fn(i64) -> i64); fn ask(&self, f: fn(i64) -> i64) -> i64; }
             struct B { all: vec<fn(i64) -> i64> }
             impl Bus for B { fn on(&mut self, f: fn(i64) -> i64) { self.all.push(f); } fn ask(&self, f: fn(i64) -> i64) -> i64 { f(1) } }
             fn put<T: Bus>(b: &mut T, f: fn(i64) -> i64) { b.on(f); }";
        messages(&format!(
            "{bus}\nfn f(b: &mut dyn Bus) {{ let mut k = 5; {code} k += 1; }}\nfn main() {{}}\n"
        ))
    };
    let none = Vec::<String>::new();
    assert_eq!(of("b.on(|x| x + k);"), none);
    assert_eq!(
        of("let mut c = B { all: [] }; put(&mut c, |x| x + k);"),
        none
    );
    assert_eq!(of("b.on(move |x| { k += x; k });"), none);
    let kept = "E0408: this lambda changes `k`, which others see as well, so it cannot be kept; with `move` it changes a copy of its own, and an `Rc<RefCell<_>>` is shared";
    assert_eq!(of("b.on(|x| { k += x; k });"), [kept]);
    // Who counts the owners would find those of a lambda that is gone.
    let owner = "let a = arc::new(k); b.on(|x| x + *a); assert(";
    assert_eq!(of(&format!("{owner}*a > 0);")), none);
    assert!(of(&format!("{owner}arc::strong_count(&a) > 0);"))[0].starts_with("E0408"));
    assert_eq!(of("b.on(|x| x + 1); assert(b.ask(|x| x + k) > 0);"), none);
}

/// What a number has by itself in Rust and not here is not taken from a trait: that would be
/// another function than in Rust, or one that calls itself for ever.
#[test]
fn a_function_that_only_the_numbers_of_rust_have_is_not_taken_from_a_trait() {
    let float = "trait Float { fn algebraic_add(self, o: f64) -> f64; fn half(self) -> f64; }\n";
    let handed_on = "impl Float for f64 { fn algebraic_add(self, o: f64) -> f64 { self.algebraic_add(o) } fn half(self) -> f64 { self / 2.0 } }\nfn main() {}";
    assert_eq!(
        messages(&format!("{float}{handed_on}")),
        ["E0102: in Rust `algebraic_add` here is the function that `f64` has by itself, not the one being written, and Graft has none; write out what it does"]
    );
    let of_trait = "impl Float for f64 { fn algebraic_add(self, o: f64) -> f64 { self } fn half(self) -> f64 { self / 2.0 } }\n";
    let with = |call: &str| {
        messages(&format!(
            "{float}{of_trait}fn main() {{ print({call}); }}\n"
        ))
    };
    assert_eq!(
        with("1.0.algebraic_add(2.0)"),
        ["E0102: in Rust `algebraic_add` here is the function that `f64` has by itself, not the one of `Float`, and Graft has none; the one of the trait is `Float::algebraic_add`"]
    );
    // Said like that it is clear, and so is a name that no number has.
    assert_eq!(with("Float::algebraic_add(1.0, 2.0)"), Vec::<String>::new());
    assert_eq!(with("1.0.half()"), Vec::<String>::new());
}

#[test]
fn a_trait_is_checked_where_it_stands() {
    for (src, codes) in [
        ("trait A { fn f(&self); fn f(&self); }", vec!["E0501"]),
        ("trait A { fn f(&self) -> Nope; }", vec!["E0504"]),
        ("trait A: Nope { fn f(&self); }", vec!["E0504"]),
        ("trait A {} trait A {}", vec!["E0103"]),
        ("trait A {} struct A {}", vec!["E0103"]),
        ("trait A { let x = 1; }", vec!["E0002"]),
        ("trait A { fn f(&self) }", vec!["E0002"]),
        (
            "trait A { type Out; fn f(&self) -> Self::Out; const N: i32; }",
            vec![],
        ),
        ("trait A: Display + Debug + Clone + Send {}", vec![]),
        ("trait A<T> { fn f(&self, t: T) -> Vec<T>; }", vec![]),
        // It says what a function of the types would.
        ("struct S; impl std::fmt::Debug for S {}", vec!["E0002"]),
        ("fn f(x: &dyn Any) {}", vec!["E0005"]),
        (
            "trait A {} trait B {} fn f(x: &(dyn A + B)) {}",
            vec!["E0005"],
        ),
        ("trait A {} impl A for (i32, i32) {}", vec!["E0002"]),
    ] {
        let whole = format!("{src}\nfn main() {{}}\n");
        assert_eq!(diag_codes(&whole), codes, "{src}");
    }
}

/// A function of a type has the effects its trait declares, since whoever calls it by the
/// trait sees nothing else.
#[test]
fn an_effect_has_to_be_declared_in_the_trait() {
    let src = |of_trait: &str| {
        format!(
            "trait Say {{ fn say(self: &Self){of_trait}; }}\n\
             struct A;\nfn A::say(self: &A) uses io {{ print(1); }}\n\
             fn all(v: &[dyn Say]) uses io {{ for s in v {{ s.say(); }} }}\n\
             fn main() {{ all([A]); }}\n"
        )
    };
    assert_eq!(messages(&src(" uses io")), Vec::<String>::new());
    assert_eq!(
        messages(&src("")),
        ["E0301: `A::say` has effect `io`, but `say` of the trait `Say` does not declare it"]
    );
}

/// What stands for a trait in canonical text, which leaves out what the compiler sees by
/// itself.
#[test]
fn traits_have_one_canonical_form() {
    let print = |src: &str| {
        let file = parse_file(src, 0).expect("it parses");
        print_file(&file.items, &file.end_comments)
    };
    let rust = "\
/// What can be drawn.
pub trait Draw<T: Clone>: Named + std::fmt::Display + Send where T: Copy {
    /// On paper.
    #[inline]
    fn draw(&self, on: &mut T, at: [i32; 2]) -> Option<Self::Ink>;
    fn twice(&mut self, on: &mut T) { /* inside */ self.draw(on); self.draw(on); }
    const DEPTH: usize = 3;
    type Ink: Default;
    // the end
}
fn all<T, D>(list: &[Box<dyn Draw<T> + Send>], first: &D, any: impl Named) -> impl Named where D: Draw<T> + ?Sized, T: Clone { any }
fn cast(d: Dot) -> Vec<Box<dyn Named>> { vec![Box::new(d) as Box<dyn Named>] }
impl<T: Named> Named for Vec<T> { fn name(&self) -> String { <T as Named>::name(&self[0]) } }
";
    let graft = "\
// What can be drawn.
trait Draw<T>: Named + Display {
    // On paper.
    fn draw(self: &Self, on: &mut T, at: vec<i32>) -> option<Self::Ink>;
    fn twice(self: &mut Self, on: &mut T);
    const DEPTH: u64;
    type Ink;
    // the end
}

fn all<T, D: Draw<T>, U: Named>(list: &[dyn Draw<T>], first: &D, any: U) -> dyn Named { any }

fn cast(d: Dot) -> vec<dyn Named> { [d as dyn Named] }

fn <vec>::name<T: Named>(self: &vec<T>) -> string { T::name(&self[0]) }
";
    assert_eq!(print(rust), graft);
    assert_eq!(print(graft), graft);
}

/// What runs goes on with the tables it has. A function of a type that changes counts for
/// values that are there already, and one that finds its functions in another order than their
/// tables have them never gets to see those.
#[test]
fn a_running_program_can_get_other_functions_for_its_values() {
    use graft::hot::{Image, Takes};
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    let version = |of_trait: &str, body: &str, round: &str| {
        let src = format!(
            "trait Shape {{ {of_trait} fn size(self: &Self) -> i64; }}\n\
             struct Dot {{ n: i64 }}\n\
             fn Dot::size(self: &Dot) -> i64 {{ {body} }}\n\
             fn Dot::other(self: &Dot) -> i64 {{ 1000 }}\n\
             fn round(list: &[dyn Shape]) -> i64 {{ {round} }}\n\
             fn main() {{ let list: vec<dyn Shape> = [Dot {{ n: 1 }}, Dot {{ n: 2 }}]; loop {{ print(round(&list)); sleep_ms(5); }} }}\n"
        );
        let project = project_from(&src).unwrap_or_else(|d| panic!("{}", d.to_human()));
        let sigs = check::signatures(&project.items);
        assert_eq!(messages(&src), Vec::<String>::new());
        assert!(check::check_with(&project, &sigs).is_empty());
        (project, sigs)
    };
    let sum = "list.map(|s| s.size()).sum()";
    let (project, sigs) = version("", "self.n", sum);
    let mut image = Image::new(&project, &sigs).expect("it is built");
    let streams = [Stdio::null(), Stdio::piped(), Stdio::inherit()];
    let mut child = image.start(&[], streams).expect("it starts");
    let out = child.stdout.take().expect("its output");
    let mut lines = BufReader::new(out).lines().map(|l| l.expect("a line"));
    let mut seen = |wanted: &str, before: &str| {
        // Some lines from before can still be on their way.
        let next = lines.by_ref().take(2000).find(|l| l != before);
        assert_eq!(next.as_deref(), Some(wanted));
    };
    seen("3", "");
    let (project, sigs) = version("", "self.n * 10", sum);
    let applied = image
        .replace(&project, &sigs, Takes::Changes)
        .expect("it changes");
    assert_eq!(applied.live, ["Dot::size"]);
    seen("30", "3");
    let of_trait = "fn other(self: &Self) -> i64;";
    let other = "list.map(|s| s.size() + s.other()).sum()";
    let (project, sigs) = version(of_trait, "self.n * 100", other);
    let applied = image
        .replace(&project, &sigs, Takes::Changes)
        .expect("it changes");
    assert!(applied.waiting.iter().any(|f| f == "round"), "{applied:?}");
    seen("300", "30");
    let _ = child.kill();
    let _ = child.wait();
}

/// What a value is in the reference that random programs are compared with.
#[derive(Clone)]
enum Model {
    Dot(i64),
    Text(String),
}

impl Model {
    fn area(&self) -> i64 {
        match self {
            Model::Dot(n) => *n,
            Model::Text(t) => t.len() as i64,
        }
    }

    fn grow(&mut self) {
        match self {
            Model::Dot(n) => *n += 1,
            Model::Text(t) => t.push('x'),
        }
    }

    fn end(self) -> String {
        match self {
            Model::Dot(n) => format!("dot {n}"),
            Model::Text(t) => t,
        }
    }
}

/// A function that moves values between two variables, a list, an option and a map in every
/// order, and what it prints.
fn shuffled(seed: u64) -> (String, String) {
    use std::fmt::Write;
    let mut rng = common::random_program::Rng::new(seed);
    let (mut code, mut out) = (String::new(), String::new());
    let made = |n: usize| match n % 2 {
        0 => (format!("dot({n})"), Model::Dot(n as i64)),
        _ => (format!("text({n})"), Model::Text("ab".repeat(n))),
    };
    let (mut vars, mut list) = (vec![made(1).1, made(2).1], vec![made(3).1, made(4).1]);
    let (mut maybe, mut kept) = (None::<Model>, None::<Model>);
    code.push_str("let mut x0 = text(1); let mut x1 = dot(2); let mut v = [text(3), dot(4)];\n");
    code.push_str(
        "let mut o: option<dyn Shape> = none; let mut m: map<string, dyn Shape> = new_map();\n",
    );
    for _ in 0..30 {
        let (a, b) = (rng.below(2), rng.below(6));
        let (new, model) = made(b);
        let at = rng.below(list.len().max(1));
        let line = match rng.below(17) {
            0 => {
                vars[a] = model;
                format!("x{a} = {new};")
            }
            1 => {
                list.push(model);
                format!("v.push({new});")
            }
            2 => {
                list.push(std::mem::replace(&mut vars[a], model));
                format!("v.push(replace(&mut x{a}, {new}));")
            }
            3 if !list.is_empty() => {
                vars[a] = list.remove(at);
                format!("x{a} = v.remove({at});")
            }
            4 if !list.is_empty() => {
                list[at] = model;
                format!("v[{at}] = {new};")
            }
            5 => {
                vars.swap(0, 1);
                "exchange(&mut x0, &mut x1);".to_string()
            }
            6 => {
                maybe = Some(vars[a].clone());
                format!("o = some(x{a}.clone());")
            }
            7 => {
                if let Some(s) = maybe.take() {
                    writeln!(out, "{}", s.end()).expect("a line");
                }
                "if let some(s) = take(&mut o) { print(s.end()); }".to_string()
            }
            8 => {
                vars[a].grow();
                vars[a].grow();
                format!("twice(&mut x{a});")
            }
            9 => {
                list.iter_mut().for_each(Model::grow);
                "for s in &mut v { s.grow(); }".to_string()
            }
            10 => {
                kept = Some(std::mem::replace(&mut vars[a], model));
                format!("m[\"k\"] = replace(&mut x{a}, {new});")
            }
            11 => {
                if let Some(s) = &mut kept {
                    s.grow();
                    writeln!(out, "{}", s.area()).expect("a line");
                }
                "if m.contains(\"k\") { m[\"k\"].grow(); print(m[\"k\"].area()); }".to_string()
            }
            12 => {
                vars[a] = kept.take().unwrap_or(model);
                format!("x{a} = m.remove(\"k\").unwrap_or({new});")
            }
            13 => {
                // The sum of nothing is `-0`.
                let sum: f64 = list.iter().map(|m| m.area() as f64).sum();
                writeln!(out, "{sum} {}", list.len()).expect("a line");
                "print(v.map(|s| s.area()).sum(), v.len());".to_string()
            }
            14 => {
                list.retain(|s| s.area() > 3);
                "v = v.filter(|s| s.area() > 3.0);".to_string()
            }
            15 => {
                for s in std::mem::take(&mut list) {
                    writeln!(out, "{}", s.end()).expect("a line");
                }
                "for s in take(&mut v) { print(s.end()); }".to_string()
            }
            _ => {
                writeln!(out, "{}", vars[a].area() + made(b).1.area()).expect("a line");
                format!("print(look(&x{a}) + look(&{new}));")
            }
        };
        code.push_str(&line);
        code.push('\n');
        if rng.below(60) == 0 {
            code.push_str("if v.len() < 100 { return; }\n");
            return (code, out);
        }
    }
    (code, out)
}

#[test]
fn values_that_move_around_at_random_stay_what_they_are() {
    let mut functions = String::new();
    let (mut main, mut want) = (String::from("fn main() uses io {\n"), String::new());
    for case in 0..common::setting("GRAFT_OBJECT_CASES", 60) {
        let (code, out) = shuffled(common::first_seed() + case);
        functions.push_str(&format!("fn case{case}() uses io {{\n{code}}}\n"));
        main.push_str(&format!(
            "case{case}(); let before = heap_live(); case{case}(); print(\"left {{heap_live() - before}}\");\n"
        ));
        want.push_str(&format!("{out}{out}left 0\n"));
    }
    let helpers = "fn twice(s: &mut dyn Shape) { s.grow(); s.grow(); }\nfn look(s: &dyn Shape) -> f64 { s.area() }\n";
    let src = format!("{SHAPES}{helpers}{functions}{main}}}\n");
    assert_eq!(messages(&src), Vec::<String>::new());
    for ran in run_everywhere("objects-random", &src, "") {
        assert_eq!((ran.err.as_str(), ran.code), ("", 0));
        let first = ran.out.lines().zip(want.lines()).find(|(g, w)| g != w);
        assert_eq!(first, None);
        assert_eq!(ran.out.lines().count(), want.lines().count());
    }
}

/// A handle that knows a value by a trait alone, made of one that knows its type, has a share in
/// the same value, whose end comes once and leaves nothing behind.
#[test]
fn a_shared_value_that_a_trait_stands_for_ends_once() {
    let known = "\
trait Up { fn up(&mut self); fn n(&self) -> i64; }
struct Count { n: i64, name: String }
impl Up for Count { fn up(&mut self) { self.n += 1; } fn n(&self) -> i64 { self.n } }
impl Drop for Count { fn drop(&mut self) uses io { println!(\"{} ends\", self.name); } }
fn cell(name: &str) -> Arc<RefCell<Count>> { Arc::new(RefCell::new(Count { n: 0, name: name.to_string() })) }
";
    let ways = [
        (
            "let a = cell(\"a\"); let b: Arc<RefCell<dyn Up>> = a.clone(); drop(a); b.borrow_mut().up(); println!(\"{}\", b.borrow().n());",
            "1\na ends\n",
        ),
        (
            "let a = cell(\"a\"); let b: Arc<RefCell<dyn Up>> = a.clone(); let c = b.clone(); drop(b); drop(c); println!(\"{}\", Arc::strong_count(&a));",
            "1\na ends\n",
        ),
        (
            "let a = cell(\"a\"); let w: Weak<RefCell<dyn Up>> = Arc::downgrade(&a) as Weak<RefCell<dyn Up>>; let u = w.upgrade().unwrap(); u.borrow_mut().up(); drop(u); println!(\"{} {}\", a.borrow().n, Arc::weak_count(&a)); drop(a); println!(\"{}\", w.upgrade().is_none());",
            "1 1\na ends\ntrue\n",
        ),
        (
            "let a = Arc::new(Mutex::new(Count { n: 4, name: \"m\".to_string() })); let b: Arc<Mutex<dyn Up>> = a.clone(); b.lock().unwrap().up(); println!(\"{}\", a.lock().unwrap().n); drop(a); println!(\"{}\", b.lock().unwrap().n());",
            "5\n5\nm ends\n",
        ),
        (
            "let a = Arc::new(RwLock::new(Count { n: 4, name: \"m\".to_string() })); let b: Arc<RwLock<dyn Up>> = a.clone(); b.write().unwrap().up(); println!(\"{} {}\", a.read().unwrap().n, b.read().unwrap().n());",
            "5 5\nm ends\n",
        ),
        (
            "let e: Weak<Count> = Weak::new(); let w: Weak<dyn Up> = e; println!(\"{}\", w.upgrade().is_none());",
            "true\n",
        ),
    ];
    let (mut functions, mut calls, mut all) = (String::new(), String::new(), String::new());
    for (i, (way, want)) in ways.iter().enumerate() {
        functions.push_str(&format!("fn way{i}() uses io {{ {way} }}\n"));
        calls.push_str(&format!(
            "let before = heap_live(); way{i}(); let more = heap_live() - before; println!(\"way {i} leaves {{more}}\");\n"
        ));
        all.push_str(&format!("{want}way {i} leaves 0\n"));
    }
    let used = "use std::sync::{Arc, Mutex, RwLock, Weak};\nuse std::cell::RefCell;\n";
    let source = format!("{used}{known}{functions}fn main() {{\n{calls}}}\n");
    for ran in run_everywhere("shared-objects", &source, "") {
        assert_eq!(
            (ran.out.as_str(), ran.code),
            (all.as_str(), 0),
            "{}",
            ran.err
        );
    }
}
