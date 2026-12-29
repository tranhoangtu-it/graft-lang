use std::io::{self, BufRead, BufReader, Read, Write};
fn copy_upper<R: BufRead, W: Write>(reader: R, out: &mut W) -> io::Result<usize> {
    let mut n = 0;
    for line in reader.lines() { let line = line?; writeln!(out, "{}", line.to_uppercase())?; n += 1; }
    out.flush()?;
    Ok(n)
}
fn show(out: &mut dyn Write, x: i32) -> io::Result<()> { write!(out, "<{x}>")?; out.write_all(b"!\n") }
fn banner(mut out: impl Write) -> io::Result<()> { writeln!(out, "== {} ==", 1 + 1) }
fn main() -> io::Result<()> {
    let mut buf: Vec<u8> = Vec::new();
    let n = copy_upper(&b"ab\ncd"[..], &mut buf)?;
    println!("{n} {:?} {}", String::from_utf8_lossy(&buf), buf.len());
    let n = copy_upper("x\ny\n".as_bytes(), &mut io::stdout())?; println!("{n}");
    show(&mut buf, 5)?; show(&mut io::stdout(), 6)?; println!("{}", String::from_utf8(buf.clone()).unwrap());
    banner(io::stdout())?; let mut b2 = Vec::new(); banner(&mut b2)?; println!("{}", b2.len());
    let mut text = String::new(); let mut r = BufReader::new(&b"one\ntwo\nthree"[..]);
    println!("{} {:?}", r.read_line(&mut text)?, text); r.read_to_string(&mut text)?; println!("{:?}", text);
    Ok(())
}
