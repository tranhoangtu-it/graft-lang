use std::ops::{Deref, DerefMut};
struct Pooled<T> {
    item: Option<T>,
    uses: u32,
}
impl<T> Deref for Pooled<T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.item.as_ref().unwrap()
    }
}
impl<T> DerefMut for Pooled<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.uses += 1;
        self.item.as_mut().unwrap()
    }
}
#[derive(Debug, Default)]
struct Brush {
    id: u32,
    strokes: Vec<String>,
}
impl Brush {
    fn paint(&mut self, c: &str) {
        self.strokes.push(c.to_string());
    }
    fn total(&self) -> usize {
        self.strokes.len()
    }
}
fn main() {
    let mut p = Pooled {
        item: Some(Brush {
            id: 7,
            strokes: vec![],
        }),
        uses: 0,
    };
    p.paint("red");
    p.paint("blue");
    p.strokes.push("green".to_string());
    println!("{} {} {}", p.id, p.total(), p.strokes.len());
    p.id += 1;
    println!("{:?} uses {}", *p, p.uses);
    let mut n = Pooled {
        item: Some(5),
        uses: 0,
    };
    *n += 3;
    println!("{} {}", *n, *n * 2);
}
