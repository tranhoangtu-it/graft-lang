use std::io::{self, BufRead, BufReader, Read, Write};
struct Counter<W: Write> { inner: W, bytes: usize }
impl<W: Write> Counter<W> { fn new(inner: W) -> Self { Counter { inner, bytes: 0 } } fn into_inner(self) -> W { self.inner } }
impl<W: Write> Write for Counter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> { let n = self.inner.write(buf)?; self.bytes += n; Ok(n) }
    fn flush(&mut self) -> io::Result<()> { self.inner.flush() }
}
struct Slow<'a> { data: &'a [u8], at: usize, step: usize }
impl<'a> Read for Slow<'a> { fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> { let n = self.step.min(buf.len()).min(self.data.len() - self.at); buf[..n].copy_from_slice(&self.data[self.at..self.at + n]); self.at += n; Ok(n) } }
struct Full;
impl Write for Full { fn write(&mut self, _: &[u8]) -> io::Result<usize> { Err(io::Error::new(io::ErrorKind::Other, "disk full")) } fn flush(&mut self) -> io::Result<()> { Ok(()) } }
fn report<W: Write>(w: &mut W) -> io::Result<()> { writeln!(w, "a{}", 1)?; w.write_all(b"bc")?; w.flush() }
fn main() -> io::Result<()> {
    let mut c = Counter::new(Vec::new()); report(&mut c)?; write!(c, "{:>4}", 7)?; let n = c.bytes; println!("{} {:?}", n, String::from_utf8(c.into_inner()).unwrap());
    let s = Slow { data: b"first line\nsecond\n\nlast", at: 0, step: 3 }; for line in BufReader::new(s).lines() { println!("[{}]", line?); }
    let mut all = String::new(); Slow { data: b"abcdefg", at: 0, step: 2 }.read_to_string(&mut all)?; println!("{all}");
    match report(&mut Full) { Ok(()) => println!("?"), Err(e) => println!("{e}") }
    let e = writeln!(Full, "x").unwrap_err(); println!("{}", e);
    Ok(())
}

