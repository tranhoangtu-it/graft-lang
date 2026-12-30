// Compare with rustc: when a value with a function `drop` goes away.
#![allow(unused)]
struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

struct Pair {
    a: Noisy,
    b: Noisy,
}
enum Shape {
    Two(Noisy, Noisy),
    Named { x: Noisy, y: Noisy },
    Nothing,
}
fn look(s: Shape) {
    match s {
        Shape::Two(a, _) => println!("two {}", a.0),
        Shape::Named { y, .. } => println!("named {}", y.0),
        Shape::Nothing => println!("nothing"),
    }
    println!("looked");
}
fn match_one_field() {
    look(Shape::Two(Noisy("t1"), Noisy("t2")));
    look(Shape::Named { x: Noisy("nx"), y: Noisy("ny") });
    look(Shape::Nothing);
    let p = Pair { a: Noisy("pa"), b: Noisy("pb") };
    match p {
        Pair { b, .. } => println!("pair {}", b.0),
    }
    println!("end");
}

fn guarded(o: Option<Noisy>) {
    match o {
        Some(n) if n.0 == "x" => println!("x it is {}", n.0),
        Some(n) => println!("other {}", n.0),
        None => println!("none"),
    }
    println!("looked");
}
fn match_guard() {
    guarded(Some(Noisy("x")));
    guarded(Some(Noisy("y")));
    guarded(None);
    let p = (Noisy("p1"), 5);
    match p {
        (_, n) if n > 10 => println!("big"),
        (a, n) if n > 3 => println!("mid {}", a.0),
        (a, _) => println!("small {}", a.0),
    }
    println!("end");
}

fn replace_in_match() {
    let mut state = Some(Noisy("s0"));
    for i in 0..3 {
        state = match state {
            Some(n) if i == 1 => {
                println!("seen {}", n.0);
                None
            }
            Some(n) => {
                println!("again {}", n.0);
                Some(Noisy("next"))
            }
            None => {
                println!("empty");
                Some(Noisy("fresh"))
            }
        };
        println!("round {}", i);
    }
    println!("end {}", state.is_some());
}

enum E {
    A(Noisy, i32),
    B(Noisy),
}
fn run(e: E) {
    match e {
        E::A(n, k) if k > 5 => println!("big {} {}", n.0, k),
        E::A(_, k) if k > 2 => println!("mid {}", k),
        E::A(n, _) => println!("small {}", n.0),
        E::B(n) if n.0.starts_with("z") => println!("z {}", n.0),
        E::B(_) => println!("b"),
    }
    println!("ran");
}
fn guard_moves() {
    run(E::A(Noisy("a9"), 9));
    run(E::A(Noisy("a3"), 3));
    run(E::A(Noisy("a1"), 1));
    run(E::B(Noisy("zed")));
    run(E::B(Noisy("bee")));
}

enum Msg<T> {
    Data(T, Noisy),
    Quit(Noisy),
}
fn handle<T: std::fmt::Debug>(m: Msg<T>) {
    match m {
        Msg::Data(t, _) => println!("data {:?}", t),
        Msg::Quit(q) => println!("quit {}", q.0),
    }
    println!("handled");
}
fn generic_enum() {
    handle(Msg::Data(5, Noisy("d")));
    handle(Msg::Data("text", Noisy("e")));
    handle::<i32>(Msg::Quit(Noisy("q")));
}

fn main() {
    println!("-- match one field");
    match_one_field();
    println!("-- match guard");
    match_guard();
    println!("-- replace in match");
    replace_in_match();
    println!("-- guard moves");
    guard_moves();
    println!("-- generic enum");
    generic_enum();
}
