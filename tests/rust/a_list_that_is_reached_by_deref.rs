use std::ops::{Deref, DerefMut};
struct Names {
    inner: Vec<String>,
    changes: u32,
}
impl Deref for Names {
    type Target = Vec<String>;
    fn deref(&self) -> &Vec<String> {
        &self.inner
    }
}
impl DerefMut for Names {
    fn deref_mut(&mut self) -> &mut Vec<String> {
        self.changes += 1;
        &mut self.inner
    }
}
impl Names {
    fn first_upper(&self) -> String {
        self.first().map(|s| s.to_uppercase()).unwrap_or_default()
    }
    fn count(&self) -> usize {
        self.len() * 10
    }
}
fn show(v: &[String]) {
    println!("{}", v.join("+"));
}
fn main() {
    let mut names = Names {
        inner: Vec::new(),
        changes: 0,
    };
    names.push("ann".to_string());
    names.push("bob".to_string());
    println!("{} {}", names.len(), names.is_empty());
    for n in names.iter() {
        println!("{}", n);
    }
    println!("{} {}", names[0], names.first_upper());
    names[1] = "cat".to_string();
    names.sort_by(|a, b| b.cmp(a));
    println!("{:?} {}", &*names, names.changes);
    println!("{} {}", names.contains(&"cat".to_string()), names.count());
    show(&names);
    for n in names.iter_mut() {
        n.push('!');
    }
    println!("{:?}", *names);
}
