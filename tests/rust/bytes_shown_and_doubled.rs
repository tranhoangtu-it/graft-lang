use std::io::{self, Cursor, Read, Write};
fn hexdump(mut r: impl Read, w: &mut dyn Write) -> io::Result<u64> { let mut buf = [0u8; 8]; let mut at = 0u64; loop { let n = r.read(&mut buf)?; if n == 0 { return Ok(at); } write!(w, "{at:04x} ")?; for b in &buf[..n] { write!(w, " {b:02x}")?; } for _ in n..8 { write!(w, "   ")?; } let text: String = buf[..n].iter().map(|b| if b.is_ascii_graphic() { *b as char } else { '.' }).collect(); writeln!(w, "  |{text}|")?; at += n as u64; } }
struct Tee<A: Write, B: Write> { a: A, b: B }
impl<A: Write, B: Write> Write for Tee<A, B> { fn write(&mut self, buf: &[u8]) -> io::Result<usize> { let n = self.a.write(buf)?; self.b.write_all(&buf[..n])?; Ok(n) } fn flush(&mut self) -> io::Result<()> { self.a.flush()?; self.b.flush() } }
fn main() -> io::Result<()> {
    let n = hexdump(&b"Hello, world!\n\x00\xff"[..], &mut io::stdout())?; println!("{n}"); let mut text = Vec::new(); hexdump(Cursor::new(vec![1u8, 2, 250]), &mut text)?; print!("{}", String::from_utf8(text).unwrap());
    let mut tee = Tee { a: Vec::new(), b: io::stdout() }; writeln!(tee, "both {}", 1)?; tee.write_all(b"raw\n")?; tee.flush()?; println!("{:?}", tee.a);
    let mut c = Cursor::new(Vec::new()); c.write_all(b"abcdef")?; c.set_position(2); c.write_all(b"XY")?; println!("{:?} {}", String::from_utf8(c.get_ref().clone()).unwrap(), c.position()); c.set_position(0); let mut s = String::new(); c.read_to_string(&mut s)?; println!("{s}");
    let mut src = Cursor::new("copy me"); let mut dst: Vec<u8> = Vec::new(); println!("{} {}", io::copy(&mut src, &mut dst)?, dst.len()); let mut three = [0; 3]; let e = Cursor::new([1u8, 2]).read_exact(&mut three); println!("{:?}", e.is_err()); Ok(())
}
