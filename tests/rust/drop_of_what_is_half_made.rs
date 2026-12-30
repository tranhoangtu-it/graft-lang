// What is there of a value goes away before anything else when `?` leaves the function while
// the rest of it is made.
struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

struct Pair {
    a: Noisy,
    b: Noisy,
    more: Vec<Noisy>,
}

fn open(name: &'static str, ok: bool) -> Result<Noisy, String> {
    println!("open {}", name);
    if ok {
        Ok(Noisy(name))
    } else {
        Err(format!("no {}", name))
    }
}

fn given(name: &'static str) -> Option<Noisy> {
    if name == "none" {
        None
    } else {
        Some(Noisy(name))
    }
}

fn pair(ok: bool) -> Result<Pair, String> {
    let _guard = Noisy("guard");
    Ok(Pair {
        b: open("b", true)?,
        a: open("a", true)?,
        more: vec![open("first", true)?, open("second", ok)?],
    })
}

fn in_a_block() -> Option<usize> {
    let pair = {
        let _inner = Noisy("inner");
        (Noisy("made"), given("none")?)
    };
    Some(pair.1.0.len())
}

fn returned(arg: Noisy) -> Option<(Noisy, Noisy)> {
    let _guard = Noisy("guard");
    return Some((arg, given("none")?));
}

fn in_an_arm(o: Option<Noisy>) -> Option<(Noisy, Noisy)> {
    match o {
        Some(x) => {
            let _inner = Noisy("inner");
            Some((x, given("none")?))
        }
        None => None,
    }
}

fn three(_a: Noisy, _b: &Noisy, _c: Noisy) -> i64 {
    println!("called");
    3
}

fn arguments(last: &'static str) -> Option<i64> {
    let _guard = Noisy("guard");
    let r = three(given("moved")?, &given("lent")?, given(last)?);
    println!("then");
    Some(r)
}

fn arguments_at_the_end(last: &'static str) -> Option<i64> {
    let _guard = Noisy("guard");
    Some(three(given("moved")?, &given("lent")?, given(last)?))
}

fn arguments_returned(last: &'static str) -> Option<i64> {
    let _guard = Noisy("guard");
    return Some(three(given("moved")?, &given("lent")?, given(last)?));
}

fn main() {
    match pair(false) {
        Ok(_) => println!("ok"),
        Err(e) => println!("{}", e),
    }
    println!("--");
    if let Ok(p) = pair(true) {
        println!("{} {} {}", p.a.0, p.b.0, p.more.len());
    }
    println!("--");
    println!("{:?}", in_a_block());
    println!("{}", returned(Noisy("arg")).is_none());
    println!("{}", in_an_arm(Some(Noisy("arg"))).is_none());
    for last in ["none", "last"] {
        println!("-- {}", last);
        println!("{:?}", arguments(last));
        println!("{:?}", arguments_at_the_end(last));
        println!("{:?}", arguments_returned(last));
    }
}
