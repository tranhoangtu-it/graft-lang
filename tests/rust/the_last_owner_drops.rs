use std::rc::Rc;
struct Guard { name: String }
impl Drop for Guard { fn drop(&mut self) { println!("drop {}", self.name); } }
struct Holder { g: Rc<Guard>, id: u32 }
fn pass(g: Rc<Guard>) -> usize { println!("pass {}", g.name); Rc::strong_count(&g) }
fn main() {
    let a = Rc::new(Guard { name: "a".to_string() });
    let b = Rc::clone(&a);
    println!("{} {}", pass(a.clone()), b.name);
    let h = Holder { g: Rc::clone(&a), id: 1 };
    drop(a);
    println!("a gone");
    { let c = Rc::new(Guard { name: String::from("c") }); let _d = c.clone(); println!("in {}", c.name); }
    drop(b);
    println!("b gone {}", h.id);
    let list: Vec<Rc<Guard>> = vec![h.g.clone(), Rc::new(Guard { name: "x".into() })];
    drop(h);
    println!("h gone");
    for g in &list { println!("{}", g.name); }
    drop(list);
    println!("end");
}
