use std::fmt::Write as FmtWrite;
use std::io::{self, Write};
fn show(out: &mut impl std::fmt::Write, n: i32) -> std::fmt::Result { write!(out, "n={}", n)?; out.write_char(';') }
fn showd(out: &mut dyn std::fmt::Write, n: i32) -> std::fmt::Result { for i in 0..n { write!(out, "{i} ")?; } Ok(()) }
fn report<W: Write>(w: &mut W, items: &[(&str, i32)]) -> io::Result<()> { for (k, v) in items { writeln!(w, "{:<5}{:>4}", k, v)?; } w.flush() }
fn main() -> io::Result<()> {
    let mut s = String::new(); show(&mut s, 3).unwrap(); showd(&mut s, 3).unwrap(); println!("{s}");
    let mut buf: Vec<u8> = Vec::new(); report(&mut buf, &[("a", 1), ("bb", 22)])?; println!("{} {:?}", buf.len(), String::from_utf8_lossy(&buf));
    let out = io::stdout(); let mut lock = out.lock(); report(&mut lock, &[("x", 9)])?; writeln!(lock, "done")?; Ok(())
}