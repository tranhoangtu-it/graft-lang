trait Priced { fn price(&self) -> f64; fn discount(&mut self, by: f64); }
#[derive(Clone)]
struct Pen { p: f64 }
impl Priced for Pen { fn price(&self) -> f64 { self.p } fn discount(&mut self, by: f64) { self.p -= by; } }
fn cheaper(p: &mut dyn Priced) -> f64 { p.discount(0.5); p.price() }
fn main() {
    let mut all: Vec<Box<dyn Priced>> = vec![Box::new(Pen { p: 3.0 }), Box::new(Pen { p: 4.0 })];
    for p in all.iter_mut() { println!("{:.2}", cheaper(p.as_mut())); }
    for p in all.iter_mut() { let x = cheaper(p.as_mut()); println!("{:.2}", x); }
    for p in all.iter_mut() { p.as_mut().discount(1.0); println!("{:.2}", p.as_ref().price()); }
    println!("{:.1} {}", cheaper(all[1].as_mut()), all.len());
    let text = format!("{}!", cheaper(all[0].as_mut()));
    println!("{}", text);
}
