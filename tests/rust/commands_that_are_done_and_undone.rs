use std::collections::HashMap;
use std::fmt::Debug;
trait Command: Debug { fn execute(&self, stack: &mut Vec<i64>) -> Result<(), String>; fn undo(&self, stack: &mut Vec<i64>); fn boxed_clone(&self) -> Box<dyn Command>; }
#[derive(Debug, Clone)] struct Push(i64);
#[derive(Debug, Clone)] struct BinOp { name: &'static str, f: fn(i64, i64) -> i64 }
impl Command for Push { fn execute(&self, s: &mut Vec<i64>) -> Result<(), String> { s.push(self.0); Ok(()) } fn undo(&self, s: &mut Vec<i64>) { s.pop(); } fn boxed_clone(&self) -> Box<dyn Command> { Box::new(self.clone()) } }
impl Command for BinOp { fn execute(&self, s: &mut Vec<i64>) -> Result<(), String> { let b = s.pop().ok_or("empty")?; let a = s.pop().ok_or_else(|| format!("{} needs two", self.name))?; s.push((self.f)(a, b)); Ok(()) } fn undo(&self, s: &mut Vec<i64>) { s.pop(); } fn boxed_clone(&self) -> Box<dyn Command> { Box::new(self.clone()) } }
impl Clone for Box<dyn Command> { fn clone(&self) -> Self { self.boxed_clone() } }
struct Machine { stack: Vec<i64>, done: Vec<Box<dyn Command>>, macros: HashMap<String, Vec<Box<dyn Command>>> }
impl Machine {
    fn new() -> Self { Machine { stack: vec![], done: vec![], macros: HashMap::new() } }
    fn run(&mut self, c: Box<dyn Command>) -> Result<(), String> { c.execute(&mut self.stack)?; self.done.push(c); Ok(()) }
    fn define(&mut self, name: &str, cs: Vec<Box<dyn Command>>) { self.macros.insert(name.to_string(), cs); }
    fn call(&mut self, name: &str) -> Result<usize, String> { let cs = self.macros.get(name).cloned().ok_or_else(|| format!("no macro {name}"))?; let n = cs.len(); for c in cs { self.run(c)?; } Ok(n) }
}
fn parse(word: &str) -> Result<Box<dyn Command>, String> { match word { "+" => Ok(Box::new(BinOp { name: "add", f: |a, b| a + b })), "*" => Ok(Box::new(BinOp { name: "mul", f: |a, b| a * b })), n => n.parse::<i64>().map(|n| Box::new(Push(n)) as Box<dyn Command>).map_err(|e| format!("{n}: {e}")) } }
fn main() {
    let mut m = Machine::new();
    for w in "2 3 + 4 *".split_whitespace() { let c = parse(w).unwrap(); m.run(c).unwrap(); }
    println!("{:?} {}", m.stack, m.done.len());
    m.define("sq", vec![parse("5").unwrap(), parse("*").unwrap()]);
    println!("{:?} {:?}", m.call("sq"), m.stack); println!("{:?} {:?}", m.call("sq"), m.stack); println!("{:?}", m.call("zz"));
    println!("{:?}", parse("x1").err()); m.stack.clear(); println!("{:?}", m.run(parse("+").unwrap()));
    if let Some(c) = m.done.first() { println!("{:?}", c); }
}