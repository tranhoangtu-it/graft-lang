use std::collections::{HashMap, VecDeque};
#[derive(Clone, Debug, PartialEq)]
enum State { New, Active, Ok(String), Long, Missing }
struct Frame { node: usize, next: usize, text: String, long: bool }
fn trim(s: &str) -> &str { s.trim() }
fn shout(s: &str) -> String { s.to_uppercase() }
fn quote(l: &str) -> Option<&str> { if l == ">" { return Some(""); } l.strip_prefix("> ").map(trim) }
fn zeros() -> [i64; 5] { Default::default() }
fn walk(parts: &[Vec<Result<String, usize>>], root: usize) -> Vec<State> {
    let mut state = vec![State::New; parts.len()];
    state[root] = State::Active;
    let mut stack = vec![Frame { node: root, next: 0, text: String::new(), long: false }];
    while let Some(top) = stack.last_mut() {
        let node = top.node;
        if top.next == parts[node].len() {
            let f = stack.pop().unwrap();
            state[node] = if f.long { State::Long } else { State::Ok(f.text) };
            continue;
        }
        let failure;
        match &parts[node][top.next] {
            Ok(s) => { top.text += s; if top.text.len() > 12 { top.long = true; } top.next += 1; continue; }
            Err(t) => {
                let t = *t;
                if t >= parts.len() { failure = State::Missing; }
                else {
                    match &state[t] {
                        State::New => { state[t] = State::Active; stack.push(Frame { node: t, next: 0, text: String::new(), long: false }); continue; }
                        State::Ok(s) => { top.text.push_str(s); top.next += 1; continue; }
                        other => failure = other.clone(),
                    }
                }
            }
        }
        for f in stack.drain(..) { state[f.node] = failure.clone(); }
    }
    state
}
fn grade(n: i64) -> String {
    let name;
    let low: bool;
    if n >= 90 { name = "A".to_string(); low = false; } else if n >= 50 { name = format!("B{}", n); low = false; } else { name = "C".to_string(); low = true; }
    format!("{name}{}", if low { "!" } else { "" })
}
fn main() {
    println!("{:?} {:?} {:?}", quote("> hi "), quote(">"), quote("x"));
    println!("{:?}", Some("ab".to_string()).as_deref().map(shout));
    println!("{:?}", zeros());
    let parts = vec![vec![Ok("a".to_string()), Err(1)], vec![Ok("b".to_string()), Err(2), Ok("c".to_string())], vec![Ok("0123456789".to_string())], vec![Err(9)], vec![Err(4)]];
    for r in [0, 3, 4] { println!("{:?}", walk(&parts, r)); }
    println!("{} {} {}", grade(95), grade(60), grade(10));
    let mut queues: Vec<[VecDeque<usize>; 2]> = (0..3).map(|_| Default::default()).collect();
    queues[1][1].push_back(7); queues[1][0].push_back(8);
    println!("{:?} {}", queues, queues[0].len());
    let grid: [[i32; 3]; 2] = Default::default(); println!("{:?}", grid);
    let m: HashMap<String, [i64; 2]> = Default::default(); println!("{}", m.len());
    for d in 0..2 {
        let range = if d == 0 { 1 + 1..4 } else { 0..2 };
        println!("{:?}", range.into_iter().map(|x| x * 10).collect::<Vec<_>>());
    }
}
