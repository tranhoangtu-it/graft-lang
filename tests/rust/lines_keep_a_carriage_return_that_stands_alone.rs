// Only `\n` and `\r\n` end a line: a `\r` that stands alone stays part of it.
use std::io::{BufRead, Cursor};

fn main() {
    println!("{:?}", "a\r\nc\r".lines().collect::<Vec<_>>());
    println!("{:?}", "x\r".lines().collect::<Vec<_>>());
    println!("{:?}", "x\r".lines().next().map(|l| l.len()));
    let text = "a\r\nb\rc\n\r\n\rd\r";
    println!("{:?}", text.lines().collect::<Vec<_>>());
    println!("{:?}", text.lines().rev().collect::<Vec<_>>());
    println!("{:?}", "\r".lines().collect::<Vec<_>>());
    println!("{:?}", "\r\n".lines().collect::<Vec<_>>());
    println!("{:?}", "\n\r".lines().collect::<Vec<_>>());
    println!("{:?}", "\r\r\n".lines().collect::<Vec<_>>());
    println!("{:?}", "a\n\nb\n".lines().collect::<Vec<_>>());
    println!("{:?}", "".lines().count());
    println!("{:?}", String::from("x\r\ny\r").lines().map(|l| l.len()).collect::<Vec<_>>());
    let cursor = Cursor::new("p\r\nq\r");
    println!("{:?}", cursor.lines().map(|l| l.unwrap()).collect::<Vec<_>>());
    println!("{:?}", "one\r\ntwo\r".split('\n').map(|l| l.trim_end_matches('\r')).collect::<Vec<_>>());
    println!("{:?}", "a b\r\nc d\r".split_whitespace().collect::<Vec<_>>());
}
