use std::io::Write;
use std::process::{Child, Command, Stdio};

fn say(child: &mut Child, text: &str) {
    let stdin = child.stdin.as_mut().unwrap();
    stdin.write_all(text.as_bytes()).unwrap();
}

fn main() {
    let mut child = Command::new("sort").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    say(&mut child, "cherry pie\n");
    say(&mut child, "apple pie\n");
    say(&mut child, "banana split\n");
    if let Some(stdin) = child.stdin.as_mut() { stdin.write_all(b"damson jam\n").unwrap(); }
    if let Some(mut stdin) = child.stdin.take() { stdin.write_all(b"elder flower\n").unwrap(); }
    let out = child.wait_with_output().unwrap();
    println!("{:?}", String::from_utf8_lossy(&out.stdout).lines().collect::<Vec<_>>());
    let mut child = Command::new("sort").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        writeln!(stdin, "zebra crossing").unwrap();
        writeln!(stdin, "yellow line").unwrap();
    }
    let status = child.wait().unwrap();
    println!("{}", status.success());
}
