use std::fmt::{self, Display, Write as _};
struct Table { title: String, cols: Vec<String>, rows: Vec<Vec<String>> }
impl Table {
    fn new<T: Into<String>>(title: T, cols: &[&str]) -> Self { Table { title: title.into(), cols: cols.iter().map(|c| c.to_string()).collect(), rows: vec![] } }
    fn row(&mut self, cells: Vec<&dyn Display>) -> &mut Self { self.rows.push(cells.iter().map(|c| c.to_string()).collect()); self }
    fn widths(&self) -> Vec<usize> { (0..self.cols.len()).map(|i| self.rows.iter().map(|r| r[i].chars().count()).chain([self.cols[i].len()]).max().unwrap()).collect() }
}
impl Display for Table {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let w = self.widths();
        let line = |ch: &str| w.iter().map(|&n| ch.repeat(n + 2)).collect::<Vec<_>>().join("+");
        writeln!(f, "{:^1$}", self.title, w.iter().sum::<usize>() + 3 * w.len() - 1)?;
        writeln!(f, "{}", line("="))?;
        let cells = |r: &[String]| r.iter().enumerate().map(|(i, c)| format!(" {:<1$} ", c, w[i])).collect::<Vec<_>>().join("|");
        writeln!(f, "{}", cells(&self.cols))?;
        writeln!(f, "{}", line("-"))?;
        for r in &self.rows { writeln!(f, "{}", cells(r))?; }
        Ok(())
    }
}
fn bar(n: usize, max: usize, width: usize) -> String { let k = n * width / max; format!("{}{}", "█".repeat(k), "░".repeat(width - k)) }
fn main() {
    let mut t = Table::new("Results", &["name", "score", "ok"]);
    t.row(vec![&"ann", &12.5, &true]).row(vec![&"bartholomew", &7, &false]);
    print!("{}", t);
    let mut s = String::new();
    write!(s, "{:>5}|{:<5}|{:^5}", 1, 2, 3).unwrap();
    writeln!(s).unwrap();
    write!(&mut s, "{:+.2}", 12345.678).ok();
    println!("{}", s.lines().next().unwrap());
    for (i, n) in [3usize, 7, 10].iter().enumerate() { println!("{i} {} {:>3}%", bar(*n, 10, 10), n * 10); }
    println!("{:-<20}", "");
    println!("{:=^20}", " mid ");
    println!("{:>width$.prec$}|{:<w2$}|", 3.14159, "x", width = 10, prec = 3, w2 = 4);
}

