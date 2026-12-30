// What `main` gives is the number the program ends with, after everything in it has ended.
use std::process::ExitCode;

fn read(text: &str) -> Result<i32, String> {
    text.parse::<i32>().map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    for text in ["12", "x"] {
        match read(text) {
            Ok(n) if n < 0 => return ExitCode::FAILURE,
            Ok(n) => println!("read {}", n),
            Err(why) => println!("cannot read `{}`: {}", text, why),
        }
    }
    if read("7") == Ok(7) {
        return ExitCode::from(0);
    }
    ExitCode::SUCCESS
}
