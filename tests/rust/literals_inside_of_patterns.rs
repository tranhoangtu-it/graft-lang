// Compare with rustc: literals inside of patterns.
#![allow(unused)]
struct Gf(u8);
impl Gf { const ZERO: u8 = 0; const MAX: u8 = 255; fn f(&self) -> &'static str { match self.0 { Self::ZERO => "zero", Self::MAX => "max", _ => "x" } } }
const LIMIT: i32 = 10;
fn cmd(line: &str) -> String {
    let parts: Vec<&str> = line.split_whitespace().collect();
    match parts.as_slice() {
        ["add", name, rest @ ..] => format!("add {name} {}", rest.len()),
        ["del" | "rm", name] => format!("del {name}"),
        [a, "to", b] | [a, _, "to", b] => format!("{a}->{b}"),
        [first, .., last] => format!("{first}..{last}"),
        [one] => format!("one {one}"),
        [] => "empty".into(),
    }
}
fn conv(line: &str) -> Option<(f64, String, String)> {
    let words: Vec<&str> = line.split(' ').collect();
    let &[number, from, "to", target] = &words[..] else { return None; };
    let Ok(n) = number.parse::<f64>() else { return None };
    Some((n, from.to_string(), target.to_string()))
}
fn opt(s: Option<&str>) -> i32 { match s { Some("x") => 1, Some("y" | "z") => 2, Some(t) if t.len() > 3 => 3, Some(_) => 4, None => 5 } }
fn main() {
    for g in [0, 5, 255] { println!("{}", Gf(g).f()); }
    for l in ["add a b c", "rm q", "x to y", "x is to y", "a b c d e", "one", ""] { println!("{}", cmd(l)); }
    println!("{:?} {:?} {:?}", conv("5 km to m"), conv("5 km m"), conv("x km to m"));
    for o in [Some("x"), Some("z"), Some("long"), Some("s"), None] { println!("{}", opt(o)); }
    let names = vec!["a", "b", "c"];
    for n in names.iter() { match n { &"a" => println!("A"), &"b" | &"c" => println!("BC"), _ => println!("?") } }
    for n in &names { match *n { "a" => println!("A"), _ => println!("-") } }
    let owned = vec!["go".to_string(), "stop".to_string()];
    match owned.iter().map(|s| s.as_str()).collect::<Vec<_>>()[..] { ["go", x] => println!("{x}"), _ => println!("no") }
    match (owned[0].as_str(), 3) { ("go", 1..=5) => println!("go few"), ("go", LIMIT) => println!("limit"), _ => println!("none") }
    let b = b"GET /";
    match b { [b'G', b'E', b'T', ..] => println!("get"), _ => println!("other") }
    match [1, 2, 3] { [1, x, ..] => println!("{x}"), [_, _, z] => println!("{z}") }
    match "a=b".split_once('=') { Some(("a", v)) => println!("{v}"), Some((k, _)) => println!("{k}"), None => {} }
    match &[1, 2, 3, 4][..] { [a, b] | [a, b, _] => println!("{a}{b}"), [a, ..] => println!("more {a}"), [] => println!("no") }
    match -5 { i32::MIN..=-1 => println!("neg"), 0 => println!("0"), _ => println!("pos") }
    match 'k' { 'a'..='j' => println!("1"), 'k' | 'l' => println!("2"), _ => println!("3") }
    match 10 { LIMIT => println!("limit"), _ => println!("no") }
    match 2.5 { x if x < 1.0 => println!("small"), _ => println!("big") }
}
