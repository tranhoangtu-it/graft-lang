use std::io::Write;
use std::process::{Command, Stdio};
use std::thread;

fn main() {
    let mut child = Command::new("sort").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    thread::spawn(move || {
        for i in (0..3000).rev() { stdin.write_all(format!("{:05} some text that fills the pipe\n", i).as_bytes()).unwrap(); }
    });
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = text.lines().collect();
    println!("{} {} {}", lines.len(), lines[0].trim(), lines[2999].trim());

    let all: Vec<_> = (0..12).map(|i| thread::spawn(move || {
        let mut child = Command::new("sort").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        {
            let stdin = child.stdin.as_mut().unwrap();
            stdin.write_all(format!("b{i}\na{i}\n").as_bytes()).unwrap();
        }
        let out = child.wait_with_output().unwrap();
        String::from_utf8_lossy(&out.stdout).split_whitespace().collect::<Vec<_>>().join(",")
    })).collect();
    for t in all { println!("{}", t.join().unwrap()); }
}
