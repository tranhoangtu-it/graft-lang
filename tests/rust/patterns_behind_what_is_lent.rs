use std::collections::HashMap;

#[derive(Debug, PartialEq, Clone, Copy)]
enum State {
    Idle,
    Busy(u8),
}

fn main() {
    let mut names: HashMap<u32, String> = HashMap::new();
    names.insert(1, "ann".to_string());
    names.insert(2, "bob".to_string());
    for id in [1, 2, 3] {
        match names.get(&id).map(|s| s.as_str()) {
            Some("ann") => println!("{} is ann", id),
            Some(other) => println!("{} is {}", id, other),
            None => println!("{} unknown", id),
        }
        match names.get_mut(&id) {
            Some(s) if s == "bob" => {
                s.push('!');
                println!("bobbed")
            }
            Some(_) => println!("someone"),
            None => println!("nobody"),
        }
    }
    let texts = vec!["x".to_string(), "yes".to_string()];
    match texts.first().map(String::as_str) {
        Some("x") => println!("x first"),
        _ => println!("other first"),
    }
    match texts.last().as_deref() {
        Some(s) => println!("last {}", s),
        None => println!("empty"),
    }
    let o: Option<String> = Some("hello".to_string());
    match o.as_deref() {
        Some("hello") => println!("hi"),
        Some(_) => println!("?"),
        None => println!("-"),
    }
    match o.as_ref().map(|s| s.len()) {
        Some(5) => println!("five"),
        _ => println!("not five"),
    }
    let mut flags = vec![true, false];
    match flags.get_mut(0) {
        Some(true) => println!("on"),
        Some(false) => println!("off"),
        None => println!("-"),
    }
    match flags.get_mut(1) {
        Some(true) => println!("on"),
        Some(false) => println!("off"),
        None => println!("-"),
    }
    match flags.last() {
        Some(true) => println!("on"),
        Some(false) => println!("off"),
        None => println!("-"),
    }
    let mut chars = vec!['a', 'b'];
    match chars.first_mut() {
        Some('a') => println!("a"),
        Some(c) => println!("{}", c),
        None => println!("-"),
    }
    match chars.last_mut() {
        Some('a') => println!("a"),
        Some(c) => {
            *c = 'z';
            println!("set")
        }
        None => println!("-"),
    }
    println!("{:?}", chars);
    let mut states = vec![State::Idle, State::Busy(0), State::Busy(4)];
    for i in 0..4 {
        match states.get_mut(i) {
            Some(State::Idle) => println!("idle"),
            Some(State::Busy(0)) => println!("busy zero"),
            Some(State::Busy(n)) => {
                *n += 1;
                println!("busy {}", n)
            }
            None => println!("out"),
        }
    }
    println!("{:?}", states);
    let mut pairs = vec![(0, "a"), (1, "b")];
    for i in 0..2 {
        match pairs.get_mut(i) {
            Some((0, x)) => println!("zero with {}", x),
            Some((n, "b")) => {
                *n += 10;
                println!("b now {}", n)
            }
            _ => println!("other"),
        }
    }
    let mut opt = Some(0u8);
    match opt.as_mut() {
        Some(0) => println!("as_mut zero"),
        Some(n) => println!("{}", n),
        None => println!("-"),
    }
    match opt.as_ref() {
        Some(0) => println!("as_ref zero"),
        Some(n) => println!("{}", n),
        None => println!("-"),
    }
    let res: Result<Option<i32>, String> = Ok(Some(0));
    match &res {
        Ok(Some(0)) => println!("ok some zero"),
        Ok(_) => println!("ok"),
        Err(e) => println!("{}", e),
    }
    match res.as_ref() {
        Ok(Some(0)) => println!("ok some zero"),
        Ok(_) => println!("ok"),
        Err(e) => println!("{}", e),
    }
}
