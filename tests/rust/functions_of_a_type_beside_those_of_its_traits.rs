trait Container { type Item; fn get(&self, i: usize) -> Option<&Self::Item>; fn first(&self) -> Option<&Self::Item> { self.get(0) } fn len(&self) -> usize; }
struct Stack<T> { items: Vec<T> }
impl<T> Container for Stack<T> { type Item = T; fn get(&self, i: usize) -> Option<&T> { self.items.get(i) } fn len(&self) -> usize { self.items.len() } }
impl<T: Clone> Stack<T> { fn first(&self) -> T { self.items[0].clone() } fn len(&self) -> i32 { -1 } }
trait Draw { fn draw(&self) -> String; }
trait Erase { fn draw(&self) -> String { String::from("erased") } }
#[derive(Clone)] enum Card { Ace, Num(u8) }
impl Draw for Card { fn draw(&self) -> String { match self { Card::Ace => "A".into(), Card::Num(n) => n.to_string() } } }
impl Erase for Card {}
fn both<T: Draw>(t: &T) -> String { t.draw() }
fn gone<T: Erase>(t: &T) -> String { t.draw() }
fn main() {
    let s = Stack { items: vec![7, 8] };
    println!("{} {:?}", s.first(), Container::first(&s));
    println!("{} {}", s.len(), Container::len(&s));
    println!("{} {}", both(&Card::Ace), gone(&Card::Num(3)));
    println!("{} {}", <Card as Draw>::draw(&Card::Num(3)), <Card as Erase>::draw(&Card::Ace));
    let cards: Vec<Box<dyn Draw>> = vec![Box::new(Card::Ace), Box::new(Card::Num(4))];
    for c in &cards { print!("{} ", c.draw()); }
    println!();
}