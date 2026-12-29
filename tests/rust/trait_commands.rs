// Undoable commands on a document
trait Command {
    fn apply(&mut self, doc: &mut String);
    fn undo(&mut self, doc: &mut String);
    fn label(&self) -> String;
}
struct Append { text: String }
struct Delete { count: usize, removed: Option<String> }
struct Replace { from: String, to: String, before: String }
struct Macro { name: String, commands: Vec<Box<dyn Command>> }

impl Command for Append {
    fn apply(&mut self, doc: &mut String) { doc.push_str(&self.text); }
    fn undo(&mut self, doc: &mut String) { let n = doc.len() - self.text.len(); doc.truncate(n); }
    fn label(&self) -> String { format!("append {:?}", self.text) }
}
impl Command for Delete {
    fn apply(&mut self, doc: &mut String) {
        let at = doc.len().saturating_sub(self.count);
        self.removed = Some(doc[at..].to_string());
        doc.truncate(at);
    }
    fn undo(&mut self, doc: &mut String) { if let Some(r) = self.removed.take() { doc.push_str(&r); } }
    fn label(&self) -> String { format!("delete {}", self.count) }
}
impl Command for Replace {
    fn apply(&mut self, doc: &mut String) { self.before = doc.clone(); *doc = doc.replace(&self.from, &self.to); }
    fn undo(&mut self, doc: &mut String) { *doc = self.before.clone(); }
    fn label(&self) -> String { format!("replace {} by {}", self.from, self.to) }
}
impl Command for Macro {
    fn apply(&mut self, doc: &mut String) { for c in self.commands.iter_mut() { c.apply(doc); } }
    fn undo(&mut self, doc: &mut String) { for i in (0..self.commands.len()).rev() { self.commands[i].undo(doc); } }
    fn label(&self) -> String {
        let all: Vec<String> = self.commands.iter().map(|c| c.label()).collect();
        format!("{} [{}]", self.name, all.join(", "))
    }
}

struct Editor { doc: String, done: Vec<Box<dyn Command>>, undone: Vec<Box<dyn Command>> }
impl Editor {
    fn run(&mut self, mut c: Box<dyn Command>) { c.apply(&mut self.doc); self.done.push(c); self.undone.clear(); }
    fn undo(&mut self) -> bool {
        match self.done.pop() {
            Some(mut c) => { c.undo(&mut self.doc); self.undone.push(c); true }
            None => false,
        }
    }
    fn redo(&mut self) -> bool {
        if let Some(mut c) = self.undone.pop() { c.apply(&mut self.doc); self.done.push(c); return true; }
        false
    }
}

fn main() {
    let mut e = Editor { doc: String::new(), done: vec![], undone: vec![] };
    e.run(Box::new(Append { text: "hello world".to_string() }));
    e.run(Box::new(Replace { from: "world".into(), to: "there".into(), before: String::new() }));
    e.run(Box::new(Delete { count: 3, removed: None }));
    println!("{}", e.doc);
    e.run(Box::new(Macro { name: "shout".to_string(), commands: vec![
        Box::new(Append { text: "!".to_string() }),
        Box::new(Replace { from: "l".to_string(), to: "L".to_string(), before: String::new() }),
        Box::new(Append { text: "!!".to_string() }),
    ] }));
    println!("{}", e.doc);
    while e.undo() { println!("undo -> {:?}", e.doc); }
    println!("{}", e.redo());
    while e.redo() {}
    println!("{:?} after {}", e.doc, e.done.len());
    e.undo();
    e.run(Box::new(Append { text: "?".into() }));
    let r = e.redo(); println!("{} {}", e.doc, r);
    for c in &e.done { println!("{}", c.label()); }
}

