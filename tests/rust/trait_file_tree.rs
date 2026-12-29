// Composite: a file tree and a menu that hold objects of their own kind
use std::fmt;

trait Node {
    fn name(&self) -> &str;
    fn size(&self) -> u64;
    fn children(&self) -> Vec<&dyn Node> { Vec::new() }
    fn add(&mut self, child: Box<dyn Node>) -> Result<(), String> { Err(format!("{} cannot hold {}", self.name(), child.name())) }
    fn is_dir(&self) -> bool { false }
}
struct File { name: String, size: u64 }
struct Dir { name: String, items: Vec<Box<dyn Node>> }
struct Link<'a> { name: &'a str, size: u64 }

impl Node for File { fn name(&self) -> &str { &self.name } fn size(&self) -> u64 { self.size } }
impl Node for Dir {
    fn name(&self) -> &str { &self.name }
    fn size(&self) -> u64 { self.items.iter().map(|i| i.size()).sum::<u64>() + 4 }
    fn add(&mut self, child: Box<dyn Node>) -> Result<(), String> {
        if self.items.iter().any(|i| i.name() == child.name()) { return Err(format!("{} exists", child.name())); }
        self.items.push(child);
        Ok(())
    }
    fn is_dir(&self) -> bool { true }
}
impl<'a> Node for Link<'a> { fn name(&self) -> &str { self.name } fn size(&self) -> u64 { self.size } }

impl Dir {
    fn new(name: &str) -> Dir { Dir { name: name.to_string(), items: vec![] } }
    fn print(&self, depth: usize) {
        println!("{}{}/ {}", "  ".repeat(depth), self.name, self.size());
        for i in &self.items { println!("{}{} {}", "  ".repeat(depth + 1), i.name(), i.size()); }
    }
    fn largest(&self) -> Option<&dyn Node> {
        let mut best: Option<&dyn Node> = None;
        for i in &self.items {
            if best.map_or(true, |b| i.size() > b.size()) { best = Some(i.as_ref()); }
        }
        best
    }
}
impl fmt::Display for Dir { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{} with {} items", self.name, self.items.len()) } }

fn file(name: &str, size: u64) -> Box<dyn Node> { Box::new(File { name: name.to_string(), size }) }

fn main() {
    let mut src = Dir::new("src");
    println!("{:?}", src.add(file("main.rs", 120)));
    println!("{:?}", src.add(file("lib.rs", 900)));
    println!("{:?}", src.add(file("lib.rs", 1)));
    println!("{:?}", src.add(Box::new(Link { name: "ln", size: 8 })));
    println!("{}", src);
    src.print(0);
    if let Some(n) = src.largest() { println!("largest {} {}", n.name(), n.size()); }
    let mut root = Dir::new("root");
    root.add(Box::new(src)).unwrap();
    root.add(file("README", 33)).unwrap();
    root.print(1);
    println!("{}", root.items.iter().filter(|i| i.is_dir()).count());
    let mut f = File { name: "x".into(), size: 1 };
    println!("{:?}", f.add(file("y", 2)));
    println!("{}", root.largest().map(|n| n.name().to_string()).unwrap_or_default());
}
