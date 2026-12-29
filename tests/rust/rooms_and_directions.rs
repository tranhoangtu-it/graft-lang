use std::collections::HashMap;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Dir { North, South, East, West }
impl Dir { fn opposite(self) -> Dir { match self { Dir::North => Dir::South, Dir::South => Dir::North, Dir::East => Dir::West, Dir::West => Dir::East } } }
impl TryFrom<&str> for Dir { type Error = String; fn try_from(s: &str) -> Result<Self, Self::Error> { Ok(match s { "n" | "north" => Dir::North, "s" | "south" => Dir::South, "e" | "east" => Dir::East, "w" | "west" => Dir::West, _ => return Err(format!("no direction {s}")) }) } }
struct Room { name: &'static str, exits: HashMap<Dir, usize>, items: Vec<String> }
struct Game { rooms: Vec<Room>, at: usize, bag: Vec<String>, turns: u32, over: bool }
enum Cmd<'a> { Go(Dir), Take(&'a str), Look, Bag, Quit }
fn parse(line: &str) -> Result<Cmd<'_>, String> {
    let mut words = line.split_whitespace();
    let verb = words.next().ok_or_else(|| "say something".to_string())?;
    let rest = words.next();
    match (verb, rest) {
        ("go", Some(d)) => Dir::try_from(d).map(Cmd::Go),
        ("take" | "get", Some(item)) => Ok(Cmd::Take(item)),
        ("take", None) => Err("take what?".into()),
        ("look", _) => Ok(Cmd::Look),
        ("bag", None) => Ok(Cmd::Bag),
        ("quit", _) => Ok(Cmd::Quit),
        (v, _) => Dir::try_from(v).map(Cmd::Go).map_err(|_| format!("I don't know how to {:?}", v)),
    }
}
impl Game {
    fn link(&mut self, a: usize, d: Dir, b: usize) { self.rooms[a].exits.insert(d, b); self.rooms[b].exits.insert(d.opposite(), a); }
    fn describe(&self) -> String {
        let r = &self.rooms[self.at];
        let mut exits: Vec<String> = r.exits.keys().map(|d| format!("{:?}", d).to_lowercase()).collect();
        exits.sort();
        format!("{} [{}]{}", r.name, exits.join(" "), if r.items.is_empty() { String::new() } else { format!(" you see {}", r.items.join(" and ")) })
    }
    fn step(&mut self, cmd: Cmd) -> String {
        self.turns += 1;
        match cmd {
            Cmd::Go(d) => match self.rooms[self.at].exits.get(&d) { Some(&to) => { self.at = to; self.describe() } None => format!("no way {:?}", d) },
            Cmd::Take(what) => {
                let room = &mut self.rooms[self.at];
                if let Some(i) = room.items.iter().position(|x| x == what) { let it = room.items.remove(i); self.bag.push(it); format!("taken: {}", what) } else { format!("no {} here", what) }
            }
            Cmd::Look => self.describe(),
            Cmd::Bag => if self.bag.is_empty() { "nothing".into() } else { self.bag.join(", ") },
            Cmd::Quit => { self.over = true; format!("bye after {} turns", self.turns) }
        }
    }
}
fn main() {
    let room = |name, items: &[&str]| Room { name, exits: HashMap::new(), items: items.iter().map(|s| s.to_string()).collect() };
    let mut g = Game { rooms: vec![room("Hall", &[]), room("Cellar", &["lamp", "rope"]), room("Garden", &["rose"])], at: 0, bag: vec![], turns: 0, over: false };
    g.link(0, Dir::South, 1);
    g.link(0, Dir::East, 2);
    for line in "look\ngo south\ntake lamp\ntake sword\nn\nup\n\ngo e\nget rose\nbag\nquit\nlook".lines() {
        if g.over { break; }
        println!("> {}", line);
        match parse(line) { Ok(c) => println!("{}", g.step(c)), Err(e) => println!("{}", e) }
    }
}
