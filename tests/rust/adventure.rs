use std::io::{self, BufRead};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Room {
    Hall,
    Library,
    Cellar,
    Garden,
}

enum Command<'a> {
    Go(&'a str),
    Take(&'a str),
    Look,
    Inventory,
    Unknown(&'a str),
}

impl<'a> From<&'a str> for Command<'a> {
    fn from(line: &'a str) -> Self {
        match line.split_once(' ') {
            Some(("go", dir)) => Command::Go(dir),
            Some(("take", item)) => Command::Take(item),
            None if line == "look" => Command::Look,
            None if line == "inv" => Command::Inventory,
            _ => Command::Unknown(line),
        }
    }
}

struct Game {
    room: Room,
    bag: Vec<String>,
    floor: Vec<(Room, &'static str)>,
}

impl Game {
    fn exit(&self, dir: &str) -> Result<Room, &'static str> {
        use Room::*;
        match (self.room, dir) {
            (Hall, "north") => Ok(Library),
            (Library, "south") | (Cellar, "up") | (Garden, "west") => Ok(Hall),
            (Hall, "down") if self.bag.iter().any(|i| i == "lamp") => Ok(Cellar),
            (Hall, "down") => Err("It is too dark to go down."),
            (Hall, "east") if self.bag.iter().any(|i| i == "key") => Ok(Garden),
            (Hall, "east") => Err("The door is locked."),
            _ => Err("You can't go that way."),
        }
    }

    fn handle(&mut self, cmd: Command) -> String {
        match cmd {
            Command::Go(dir) => match self.exit(dir) {
                Ok(next) => {
                    self.room = next;
                    format!("You enter the {next:?}.")
                }
                Err(why) => why.to_string(),
            },
            Command::Take(item) => {
                let here = self.room;
                match self.floor.iter().position(|&(r, i)| r == here && i == item) {
                    Some(at) => {
                        self.bag.push(self.floor.remove(at).1.to_string());
                        format!("Taken: {item}")
                    }
                    None => format!("No {item} here."),
                }
            }
            Command::Look => {
                let seen: Vec<_> = self.floor.iter().filter(|f| f.0 == self.room).map(|f| f.1).collect();
                format!("{:?}; you see: {}", self.room, seen.join(", "))
            }
            Command::Inventory => format!("carrying {:?}", self.bag),
            Command::Unknown(text) => format!("I don't understand '{text}'."),
        }
    }
}

fn main() {
    let mut game = Game {
        room: Room::Hall,
        bag: Vec::new(),
        floor: vec![(Room::Library, "lamp"), (Room::Cellar, "key"), (Room::Garden, "rose")],
    };
    let typed: Vec<String> = io::stdin().lock().lines().map_while(Result::ok).collect();
    let script = "look\ngo down\ngo north\ntake lamp\ngo south\ngo east\ngo down\ntake key\n\
                  go up\ngo east\nlook\ntake rose\ndance\ninv";
    let lines: Vec<&str> = if typed.is_empty() {
        script.lines().collect()
    } else {
        typed.iter().map(String::as_str).collect()
    };
    for line in lines {
        println!("> {line}");
        println!("{}", game.handle(Command::from(line.trim())));
    }
    if game.room == Room::Garden && game.bag.iter().any(|i| i == "rose") {
        println!("You win!");
    }
}
