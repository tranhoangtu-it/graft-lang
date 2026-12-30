// `lines().next()` and `lines().take(n)` leave the rest of the input for what reads after them.
use std::io::{self, BufRead, Read};

fn line() -> String {
    let mut s = String::new();
    io::stdin().read_line(&mut s).unwrap();
    s.trim_end().to_string()
}

fn main() {
    let count: usize = io::stdin().lock().lines().next().unwrap().unwrap().trim().parse().unwrap();
    let stdin = io::stdin();
    let title: String = stdin.lines().next().unwrap().unwrap();
    println!("{count} {title}");
    let rows: Vec<Vec<i32>> = io::stdin()
        .lock()
        .lines()
        .take(count)
        .map(|l| l.unwrap().split(',').map(|x| x.trim().parse().unwrap()).collect())
        .collect();
    println!("{:?} {}", rows, line());
    for (i, l) in io::stdin().lines().map(|l| l.unwrap()).enumerate().take(2) {
        println!("{i} {l}");
    }
    let mut rest = String::new();
    io::stdin().read_to_string(&mut rest).unwrap();
    println!("{:?} {}", rest, io::stdin().lines().next().is_none());
}