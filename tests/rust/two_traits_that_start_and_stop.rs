use std::ops::Add;
trait Plugin { fn start(&mut self) -> String; fn stop(&mut self) -> String { "plugin stop".into() } }
trait Service { fn start(&mut self) -> String; fn stop(&mut self) -> String { "service stop".into() } }
#[derive(Debug, Default)] struct App { log: Vec<String>, on: bool }
impl Plugin for App { fn start(&mut self) -> String { self.log.push("p".into()); "plugin".into() } }
impl Service for App { fn start(&mut self) -> String { self.on = true; self.log.push("s".into()); format!("service {}", self.log.len()) } }
impl App { fn restart(&mut self) -> String { Plugin::stop(self); Service::stop(self) + &Plugin::start(self) } }
#[derive(Debug, Clone, Copy, PartialEq)] struct V(i32, i32);
impl Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0, self.1 + o.1) } }
trait Dist { fn dist(self, o: Self) -> i32; }
trait Manh { fn dist(self, o: Self) -> i32; }
impl Dist for V { fn dist(self, o: V) -> i32 { (self.0 - o.0).pow(2) + (self.1 - o.1).pow(2) } }
impl Manh for V { fn dist(self, o: V) -> i32 { (self.0 - o.0).abs() + (self.1 - o.1).abs() } }
fn run(p: &mut dyn Plugin) -> String { p.start() + &p.stop() }
fn serve(p: &mut impl Service) -> String { p.start() + &p.stop() }
fn main() {
    let mut a = App::default();
    println!("{} / {}", run(&mut a), serve(&mut a));
    println!("{} {:?}", a.restart(), a);
    let (x, y) = (V(1, 2), V(4, 6));
    println!("{} {} {:?}", Dist::dist(x, y), <V as Manh>::dist(x, y), x + y);
}