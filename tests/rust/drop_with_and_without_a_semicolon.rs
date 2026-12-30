// What is made for a last call goes away after the variables of the block if there is no `;`
// behind it, and before them if there is one.
struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

impl Noisy {
    fn show(&self) {
        println!("show {}", self.0);
    }
}

enum Event {
    One(Noisy),
    Two(Noisy, Noisy),
    Nothing,
}

fn event(n: i64) -> Event {
    match n {
        0 => Event::One(Noisy("one")),
        1 => Event::Two(Noisy("left"), Noisy("right")),
        _ => Event::Nothing,
    }
}

fn show(n: &Noisy) {
    println!("show {}", n.0);
}

fn log(text: &str) -> usize {
    println!("log {}", text);
    text.len()
}

fn without() {
    let _a = Noisy("a");
    show(&Noisy("made"))
}

fn with() {
    let _a = Noisy("a");
    show(&Noisy("made"));
}

fn method(arg: Noisy) {
    let _a = Noisy("a");
    if arg.0 == "arg" {
        let _b = Noisy("b");
        Noisy("made").show()
    }
}

fn returned(n: i64) -> usize {
    if n > 10 {
        return log(&n.to_string());
    }
    if n > 5 {
        let _a = Noisy("a");
        return log(Noisy("made").0);
    }
    0
}

fn match_returned(n: i64) -> Option<usize> {
    let _a = Noisy("a");
    return match event(n) {
        Event::One(x) => Some(x.0.len()),
        Event::Two(_, y) => Some(log(y.0)),
        Event::Nothing => None,
    };
}

fn match_at_the_end(n: i64) -> Option<usize> {
    let _a = Noisy("a");
    match event(n) {
        Event::One(x) => Some(x.0.len()),
        Event::Two(_, y) => Some(log(y.0)),
        Event::Nothing => None,
    }
}

fn main() {
    without();
    println!("--");
    with();
    println!("--");
    method(Noisy("arg"));
    println!("--");
    println!("{} {} {}", returned(1), returned(7), returned(50));
    for n in 0..3 {
        println!("-- {}", n);
        println!("{:?}", match_returned(n));
        println!("{:?}", match_at_the_end(n));
    }
    println!("--");
    let f = |n: i64| -> usize {
        let _a = Noisy("a");
        return log(Noisy("made").0) + n as usize;
    };
    let g = |n: i64| {
        let _a = Noisy("a");
        println!("{}", n);
        Noisy("made").show()
    };
    println!("{}", f(1));
    g(2);
    let _z = Noisy("z");
    show(&Noisy("last"))
}
