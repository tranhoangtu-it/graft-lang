#[derive(Debug)]
struct Log {
    lines: Vec<String>,
}

fn note<'a>(mut to: &'a mut Log, spare: &'a mut Log, text: &str) -> usize {
    spare.lines.push(String::from("seen"));
    if to.lines.len() >= 2 {
        to = spare;
    }
    to.lines.push(text.to_string());
    to.lines.len()
}

fn main() {
    let mut a = Log { lines: vec![] };
    let mut b = Log { lines: vec![] };
    for t in ["x", "y", "z", "w"] {
        println!("{}", note(&mut a, &mut b, t));
    }
    println!("{:?}\n{:?}", a, b);
}
