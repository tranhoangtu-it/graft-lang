use std::fmt::{self, Write as _};
use std::io::{self, Write};
struct Grid {
    cells: Vec<Vec<u8>>,
}
impl fmt::Display for Grid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.cells.iter().enumerate().try_for_each(|(i, row)| {
            if i > 0 {
                writeln!(f)?;
            }
            row.iter().try_for_each(|c| match c {
                0 => write!(f, "."),
                1 => write!(f, "#"),
                _ => Ok(()),
            })
        })
    }
}
fn show(out: &mut impl Write, v: &[i32]) -> io::Result<()> {
    v.iter().try_for_each(|x| writeln!(out, "x={x}"))
}
fn show2<W: Write>(out: &mut W, v: &[i32]) -> io::Result<()> {
    v.iter().try_for_each(|x| write!(out, "<{x}>"))?;
    writeln!(out)
}
fn text(v: &[i32]) -> Result<String, fmt::Error> {
    let mut s = String::new();
    v.iter().try_for_each(|x| write!(s, "{x} "))?;
    Ok(s)
}
fn main() -> io::Result<()> {
    println!(
        "{}",
        Grid {
            cells: vec![vec![0, 1, 2], vec![1, 1, 0]]
        }
    );
    show(&mut io::stdout(), &[1, 2])?;
    let mut buf = Vec::new();
    show(&mut buf, &[3])?;
    show2(&mut buf, &[4, 5])?;
    print!("{}", String::from_utf8(buf).unwrap());
    println!("{}", text(&[7, 8]).unwrap());
    let stdout = io::stdout();
    let mut lock = stdout.lock();
    ["a", "b"].iter().try_for_each(|s| writeln!(lock, "{s}"))?;
    Ok(())
}
