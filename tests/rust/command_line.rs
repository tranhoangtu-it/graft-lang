use std::process;

#[derive(Debug, PartialEq)]
enum Command {
    Add { a: i64, b: i64 },
    Echo(String),
    Help,
}

#[derive(Debug)]
struct Config { verbose: bool, output: Option<String>, command: Command }

fn parse_args(args: &[String]) -> Result<Config, String> {
    let mut verbose = false;
    let mut output = None;
    let mut rest: Vec<&str> = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-v" | "--verbose" => verbose = true,
            "-o" | "--output" => {
                output = Some(iter.next().ok_or("missing value for --output")?.clone());
            }
            s if s.starts_with("--") => return Err(format!("unknown flag {}", s)),
            other => rest.push(other),
        }
    }
    let command = match rest.as_slice() {
        ["add", a, b] => Command::Add {
            a: a.parse().map_err(|e| format!("bad number {a}: {e}"))?,
            b: b.parse().map_err(|e| format!("bad number {b}: {e}"))?,
        },
        ["echo", words @ ..] => Command::Echo(words.join(" ")),
        ["help"] | [] => Command::Help,
        [cmd, ..] => return Err(format!("unknown command {:?}", cmd)),
    };
    Ok(Config { verbose, output, command })
}

fn main() {
    let tests = [
        vec!["add", "2", "40"],
        vec!["-v", "echo", "a", "b", "c"],
        vec!["add", "x", "1"],
        vec!["--output", "f.txt"],
        vec!["--output"],
        vec!["--nope"],
        vec!["fly", "away"],
    ];
    for t in tests.iter() {
        let args: Vec<String> = t.iter().map(|s| s.to_string()).collect();
        match parse_args(&args) {
            Ok(cfg) => {
                println!("{:?}", cfg);
                if let Command::Add { a, b } = cfg.command { println!("  = {}", a + b); }
            }
            Err(e) => eprintln!("error: {e}"),
        }
    }
    if parse_args(&[]).is_err() { process::exit(2); }
    println!("done");
}
