// A loop over `list.iter()` leaves the list as it is: its elements end where the list ends, and
// whoever counts the owners of an `Rc` in it finds them all.
use std::rc::Rc;

#[derive(Debug)]
struct Guard {
    name: String,
}

impl Drop for Guard {
    fn drop(&mut self) {
        println!("- {}", self.name);
    }
}

fn guard(name: &str) -> Guard {
    Guard { name: name.to_string() }
}

struct Room {
    guards: Vec<Guard>,
}

impl Room {
    fn call(&self) {
        for (i, g) in self.guards.iter().enumerate() {
            println!("{i} {}", g.name);
        }
    }
}

fn longest(all: &[Guard]) -> usize {
    let mut n = 0;
    for g in all.iter() {
        n = n.max(g.name.len());
    }
    n
}

fn main() {
    let list = vec![guard("ann"), guard("bo")];
    for g in list.iter() {
        println!("sees {}", g.name);
    }
    println!("looked");
    let others = vec![guard("cy"), guard("dora")];
    for (i, g) in others.iter().enumerate() {
        println!("{i} sees {}", g.name);
    }
    println!("{}", longest(&others));
    let shared = Rc::new(guard("eve"));
    let owners = vec![shared.clone(), Rc::clone(&shared), shared.clone()];
    for o in owners.iter() {
        println!("{} has {}", o.name, Rc::strong_count(o));
    }
    for o in &owners {
        println!("{}", Rc::strong_count(o));
    }
    for o in owners {
        println!("{}", Rc::strong_count(&o));
    }
    println!("{}", Rc::strong_count(&shared));
    let sent = vec![guard("hal"), guard("ida")];
    for g in sent.into_iter() {
        println!("sends {}", g.name);
    }
    println!("all gone");
    let room = Room { guards: vec![guard("flo"), guard("gil")] };
    room.call();
    println!("end");
}
