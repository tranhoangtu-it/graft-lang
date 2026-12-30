use std::io::{self, BufRead, BufReader, Read, Write, Cursor, ErrorKind};
struct Broken { left: usize } impl Read for Broken { fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> { if self.left == 0 { return Err(io::Error::new(ErrorKind::ConnectionReset, "gone away")); } let n = self.left.min(buf.len()); for b in &mut buf[..n] { *b = b'a'; } self.left -= n; Ok(n) } }
struct Full; impl Write for Full { fn write(&mut self, _b: &[u8]) -> io::Result<usize> { Err(ErrorKind::StorageFull.into()) } fn flush(&mut self) -> io::Result<()> { Ok(()) } }
fn main() { let mut b = Broken { left: 3 }; let mut s = String::new(); let e = b.read_to_string(&mut s).unwrap_err(); println!("{e} {:?} {}", e.kind(), s.len());
 let e = Full.write_all(b"abc").unwrap_err(); println!("{e} {e:?}"); let e = writeln!(Full, "x {}", 1).unwrap_err(); println!("{e} {e:?}");
 let mut c = Cursor::new(vec![1u8, 2]); let mut buf = [0u8; 4]; let e = c.read_exact(&mut buf).unwrap_err(); println!("{e} {e:?} {:?}", e.kind());
 let mut r = BufReader::new(Broken { left: 2 }); let mut line = String::new(); let e = r.read_line(&mut line).unwrap_err(); println!("{e}");
 for l in BufReader::new(&b"ok\n\xff\xfe\nlast"[..]).lines() { match l { Ok(l) => println!("{l}"), Err(e) => println!("{e} {:?}", e.kind()) } } }
