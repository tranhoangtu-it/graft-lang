use std::rc::Rc;
trait T { fn v(&self) -> i32; }
struct S { v: i32, name: String }
impl T for S { fn v(&self) -> i32 { self.v + self.name.len() as i32 } }
impl Drop for S { fn drop(&mut self) { println!("drop {}", self.name); } }
fn take(t: Rc<dyn T>) -> i32 { t.v() + Rc::strong_count(&t) as i32 }
fn look(t: &dyn T) -> i32 { t.v() }
fn both(a: &Rc<S>) -> (Rc<dyn T>, Rc<dyn T>) { (a.clone(), a.clone()) }
fn main() {
    let s = Rc::new(S { v: 1, name: "abc".into() });
    println!("{}", take(s.clone()));
    println!("{}", look(&*s));
    println!("{}", look(s.as_ref()));
    let d: Rc<dyn T> = s.clone();
    println!("{} {}", look(&*d), look(d.as_ref()));
    let mut v: Vec<Rc<dyn T>> = Vec::with_capacity(4);
    for i in 0..3 { let one = Rc::new(S { v: i, name: format!("n{i}") }); v.push(one.clone()); if i == 1 { v.push(one); } }
    println!("{}", v.iter().map(|x| x.v()).sum::<i32>());
    v.insert(0, s.clone()); v[1] = s.clone();
    println!("{}", Rc::strong_count(&s));
    let (a, b) = both(&s);
    println!("{} {}", a.v() + b.v(), Rc::strong_count(&s));
    let o: Option<Rc<dyn T>> = v.first().cloned();
    println!("{}", o.map_or(0, |t| t.v()));
    let f = |t: Rc<dyn T>| t.v();
    println!("{}", f(s.clone()));
    let bx: Vec<Box<Rc<dyn T>>> = vec![Box::new(s.clone())];
    println!("{}", bx[0].v());
    drop(v);
    println!("end");
}