use std::fmt; use std::collections::BTreeMap;
#[derive(Clone, Debug, PartialEq)] enum Cell { Empty, Num(f64), Text(String), Formula(Formula) }
#[derive(Clone, Debug, PartialEq)] enum Formula { Sum(Vec<(char, u32)>), Neg((char, u32)) }
#[derive(Debug, PartialEq)] enum SheetError { Cycle(String), NotANumber(char, u32) }
impl fmt::Display for SheetError { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { match self { Self::Cycle(p) => write!(f, "cycle at {p}"), Self::NotANumber(c, r) => write!(f, "{c}{r} is no number") } } }
#[derive(Default)] struct Sheet { cells: BTreeMap<(u32, char), Cell> }
impl Sheet {
    fn set(&mut self, at: &str, cell: Cell) -> &mut Self { let c = at.chars().next().unwrap(); let r = at[1..].parse().unwrap(); self.cells.insert((r, c), cell); self }
    fn get(&self, (c, r): (char, u32)) -> &Cell { self.cells.get(&(r, c)).unwrap_or(&Cell::Empty) }
    fn eval(&self, at: (char, u32), seen: &mut Vec<(char, u32)>) -> Result<f64, SheetError> {
        if seen.contains(&at) { return Err(SheetError::Cycle(seen.iter().map(|(c, r)| format!("{c}{r}")).collect::<Vec<_>>().join("->"))); }
        seen.push(at);
        let v = match self.get(at) { Cell::Empty => 0.0, Cell::Num(n) => *n, Cell::Text(_) => return Err(SheetError::NotANumber(at.0, at.1)), Cell::Formula(Formula::Sum(refs)) => { let mut t = 0.0; for r in refs { t += self.eval(*r, seen)?; } t } Cell::Formula(Formula::Neg(r)) => -self.eval(*r, seen)? };
        seen.pop(); Ok(v)
    }
    fn write_cell(&self, f: &mut fmt::Formatter<'_>, at: (char, u32)) -> fmt::Result { match self.get(at) { Cell::Empty => write!(f, "{:>8}", "."), Cell::Text(t) => write!(f, "{:>8}", t), _ => match self.eval(at, &mut vec![]) { Ok(v) => write!(f, "{:>8.2}", v), Err(e) => write!(f, "{:>8}", format!("#{}", match e { SheetError::Cycle(_) => "CYC", _ => "NAN" })) } } }
}
impl fmt::Display for Sheet { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { let rows = self.cells.keys().map(|(r, _)| *r).max().unwrap_or(0); for r in 1..=rows { write!(f, "{r}")?; for c in 'a'..='c' { self.write_cell(f, (c, r))?; } if r < rows { writeln!(f)?; } } Ok(()) } }
fn main() { let mut s = Sheet::default(); s.set("a1", Cell::Num(1.5)).set("b1", Cell::Num(2.0)).set("c1", Cell::Formula(Formula::Sum(vec![('a', 1), ('b', 1)]))).set("a2", Cell::Text("hi".to_string())).set("b2", Cell::Formula(Formula::Neg(('c', 1)))).set("c2", Cell::Formula(Formula::Sum(vec![('a', 2)]))).set("a3", Cell::Formula(Formula::Neg(('b', 3)))).set("b3", Cell::Formula(Formula::Neg(('a', 3)))); println!("{s}"); println!("{:?}", s.eval(('c', 1), &mut vec![])); match s.eval(('a', 3), &mut Vec::new()) { Err(e) => println!("{e}"), Ok(v) => println!("{v}") } if let Err(e) = s.eval(('c', 2), &mut vec![]) { println!("{}", e); } }