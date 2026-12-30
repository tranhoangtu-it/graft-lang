#[derive(Debug, Clone, PartialEq)]
struct Point {
    x: i32,
    y: i32,
}

#[derive(Debug)]
struct Team {
    name: String,
    members: Vec<String>,
}

fn rightmost<'a>(mut p: &'a Point, q: &'a Point) -> i32 {
    if q.x > p.x {
        p = q;
    }
    p.x + p.y
}

fn bigger<'a>(mut t: &'a Team, others: &'a [Team]) -> &'a str {
    for o in others {
        if o.members.len() > t.members.len() {
            t = o;
        }
    }
    &t.name
}

fn rename<'a>(mut t: &'a mut Team, other: &'a mut Team, to: &str) {
    if other.members.is_empty() {
        t = other;
    }
    t.name = to.to_string();
    t.members.push("new".to_string());
}

fn main() {
    let a = Point { x: 1, y: 2 };
    let b = Point { x: 5, y: 6 };
    println!("{} {:?} {:?}", rightmost(&a, &b), a, b);
    let mut solo = Team { name: "solo".to_string(), members: vec!["s".to_string()] };
    let others = vec![
        Team { name: "duo".to_string(), members: vec!["a".to_string(), "b".to_string()] },
        Team { name: "none".to_string(), members: vec![] },
    ];
    println!("{} {:?}", bigger(&solo, &others), solo);
    println!("{:?}", others);
    let mut empty = Team { name: "empty".to_string(), members: vec![] };
    rename(&mut solo, &mut empty, "renamed");
    println!("{:?} {:?}", solo, empty);
}
