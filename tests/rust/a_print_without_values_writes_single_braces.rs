// The braces of a template are doubled also where it has no values.
use std::fmt::Write;

fn main() {
    print!("{{}} {{a}}\n");
    print!("{{}}");
    println!();
    print!("a{{b}}c {{{{\n");
    println!("{{}} {{");
    print!("{{}} {}\n", 1);
    let s = format!("{{}}");
    print!("{s} {}\n", s.len());
    let mut out = String::new();
    write!(out, "{{}}").unwrap();
    writeln!(out, "{{a}}").unwrap();
    print!("{out}");
    print!("{}\n", "{{}}");
}