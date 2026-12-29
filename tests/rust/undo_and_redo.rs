#[derive(Debug, Clone)]
enum Edit { Insert { at: usize, text: String }, Delete { at: usize, len: usize } }
#[derive(Default)]
struct Editor { text: String, undo: Vec<Edit>, redo: Vec<Edit>, dirty: bool }
impl Editor {
    fn apply(&mut self, e: &Edit) -> Edit {
        match e {
            Edit::Insert { at, text } => { self.text.insert_str(*at, text); Edit::Delete { at: *at, len: text.len() } }
            Edit::Delete { at, len } => { let gone: String = self.text.drain(*at..*at + *len).collect(); Edit::Insert { at: *at, text: gone } }
        }
    }
    fn exec(&mut self, e: Edit) { let inv = self.apply(&e); self.undo.push(inv); self.redo.clear(); self.dirty = true; }
    fn undo(&mut self) -> bool { if let Some(e) = self.undo.pop() { let inv = self.apply(&e); self.redo.push(inv); true } else { false } }
    fn redo(&mut self) -> bool { match self.redo.pop() { Some(e) => { let inv = self.apply(&e); self.undo.push(inv); true } None => false } }
}
fn main() {
    let mut ed = Editor::default();
    ed.exec(Edit::Insert { at: 0, text: "hello".into() });
    ed.exec(Edit::Insert { at: 5, text: " world".into() });
    ed.exec(Edit::Delete { at: 0, len: 1 });
    ed.exec(Edit::Insert { at: 0, text: "J".into() });
    println!("{}", ed.text);
    while ed.undo() { println!("{:?}", ed.text); }
    println!("{} {} {}", ed.redo(), ed.redo(), ed.text);
    println!("{} {:?}", ed.dirty, ed.undo.last());
}
