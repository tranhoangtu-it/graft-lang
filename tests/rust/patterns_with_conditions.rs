// Compare with rustc: patterns with conditions.
#![allow(unused)]
use std::collections::{BTreeMap, HashMap, VecDeque};
#[derive(Debug, Clone, PartialEq)]
enum Cmd { Move { x: i32, y: i32 }, Say(String), Quit, Many(Vec<Cmd>) }
fn run(c: &Cmd, log: &mut Vec<String>) -> bool {
    match c {
        Cmd::Move { x, y } if x == y => log.push(format!("diag {x}")),
        Cmd::Move { x, y: 0 } => log.push(format!("h {x}")),
        &Cmd::Move { x, y } => log.push(format!("m {}", x + y)),
        Cmd::Say(s) if s.is_empty() => {}
        Cmd::Say(s) => log.push(s.clone()),
        Cmd::Many(all) if all.iter().any(|c| matches!(c, Cmd::Quit)) => { log.push("quits".into()); return false; }
        Cmd::Many(all) => { for c in all { if !run(c, log) { return false; } } }
        Cmd::Quit => return false,
    }
    true
}
fn main() {
    let mut log = vec![];
    let cmds = vec![Cmd::Move { x: 1, y: 1 }, Cmd::Move { x: 2, y: 0 }, Cmd::Move { x: 2, y: 5 }, Cmd::Say("".into()), Cmd::Say("hi".into()), Cmd::Many(vec![Cmd::Say("in".into()), Cmd::Move { x: 0, y: 0 }]), Cmd::Many(vec![Cmd::Quit]), Cmd::Quit];
    for c in &cmds { println!("{}", run(c, &mut log)); }
    println!("{:?}", log);
    let mut m: BTreeMap<String, (i32, Vec<i32>)> = BTreeMap::new();
    for (k, v) in [("a", 1), ("b", 2), ("a", 3)] { let (sum, all) = m.entry(k.to_string()).or_default(); *sum += v; all.push(v); }
    for (k, (sum, all)) in &m { println!("{k} {sum} {all:?}"); }
    for (_, (sum, all)) in m.iter_mut() { *sum *= 2; all.clear(); }
    println!("{:?}", m);
    if let Some((n, list)) = m.get_mut("a") { *n = 7; list.push(*n); }
    if let Some(&(n, _)) = m.get("a") { println!("{n}"); }
    let mut q: VecDeque<(usize, &str)> = VecDeque::from(vec![(0, "x"), (1, "y")]);
    while let Some((d, name)) = q.pop_front() { println!("{d} {name}"); if d == 0 { q.push_back((2, "z")); } }
    let h: HashMap<(i32, i32), char> = [((0, 1), 'a'), ((1, 0), 'b')].into_iter().collect();
    let mut keys: Vec<_> = h.iter().map(|(&(x, y), &c)| (c, x, y)).collect(); keys.sort();
    println!("{:?}", keys);
    let mut it = "a=1;b=2".split(';').map(|p| p.split_once('=').unwrap());
    while let Some((k, v)) = it.next() { println!("{k}{v}"); }
    let mut state = (0, None);
    loop { state = match state { (n, None) if n < 2 => (n + 1, None), (n, None) => (n, Some(n * 10)), (n, Some(t @ 1..=99)) => { println!("{n} {t}"); break; } (_, Some(_)) => break }; }
    let text = Some(String::from("abc"));
    match text.as_deref() { Some("abc") => println!("abc!"), Some(o) => println!("{o}"), None => {} }
    match &text { Some(s) if s == "x" => println!("x"), Some(s) => println!("{}", s.len()), None => {} }
    let v = vec![1, 2, 3];
    match v.as_slice() { [] => {} [x] => println!("{x}"), [x, y] => println!("{x}{y}"), [x, .., z] => println!("{x}..{z}") }
    match (v.len(), v.first()) { (0, _) => println!("empty"), (n, Some(&f)) if f > 5 => println!("{n}"), (n @ 1..=3, Some(f)) => println!("few {n} {f}"), _ => println!("many") }
}
