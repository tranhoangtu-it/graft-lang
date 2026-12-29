use std::env; use std::fs::File; use std::io::{self, BufRead, BufReader, Read};
#[derive(Debug, Default, PartialEq)] struct Counts { lines: usize, words: usize, bytes: usize }
fn count<R: BufRead>(mut input: R) -> io::Result<Counts> { let mut c = Counts::default(); let mut line = String::new(); loop { line.clear(); let n = input.read_line(&mut line)?; if n == 0 { break; } c.bytes += n; c.lines += line.ends_with('\n') as usize; c.words += line.split_whitespace().count(); } Ok(c) }
fn input(path: Option<&str>) -> io::Result<Box<dyn BufRead>> { match path { None | Some("-") => Ok(Box::new(BufReader::new(io::stdin()))), Some(p) => { let f = File::open(p)?; Ok(Box::new(BufReader::new(f))) } } }
fn main() -> io::Result<()> {
    let p = env::temp_dir().join("graft-io04.txt"); std::fs::write(&p, "one two\n\nthree  é")?;
    println!("{:?}", count(input(p.to_str())?)?); println!("{:?}", count(input(None)?)?);
    println!("{:?}", count("a b\nc".as_bytes())?); println!("{:?}", count(io::empty())?);
    let mut f = File::open(&p)?; let mut head = [0u8; 4]; f.read_exact(&mut head)?; println!("{:?}", head); let mut rest = Vec::new(); println!("{} {:?}", f.read_to_end(&mut rest)?, &rest[..3]);
    let mut b = BufReader::new(File::open(&p)?); let mut part = vec![]; println!("{} {:?}", b.read_until(b' ', &mut part)?, part); let left: Vec<String> = b.lines().collect::<Result<_, _>>()?; println!("{:?}", left);
    println!("{:?}", io::read_to_string(File::open(&p)?)?.len()); let mut few = String::new(); File::open(&p)?.take(5).read_to_string(&mut few)?; println!("{few:?}");
    match File::open("no/such/file") { Err(e) => println!("{:?}", e.kind()), Ok(_) => println!("?") } std::fs::remove_file(&p)?; Ok(())
}
