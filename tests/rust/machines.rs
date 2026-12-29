use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
enum State { Idle, Running { pid: u32, ticks: u64 }, Stopped(i32) }

#[derive(Debug)]
enum TransitionError { InvalidTransition { from: State, event: Event }, Unknown(String) }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Event { Start, Tick, Stop }

impl fmt::Display for TransitionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransitionError::InvalidTransition { from, event } => write!(f, "cannot handle {:?} in state {:?}", event, from),
            TransitionError::Unknown(name) => write!(f, "unknown machine '{}'", name),
        }
    }
}
impl std::error::Error for TransitionError {}

struct Machine { state: State, history: Vec<State> }

impl Machine {
    fn new() -> Self { Machine { state: State::Idle, history: vec![] } }
    fn handle(&mut self, event: Event) -> Result<&State, TransitionError> {
        let next = match (&self.state, event) {
            (State::Idle, Event::Start) => State::Running { pid: 100, ticks: 0 },
            (State::Running { pid, ticks }, Event::Tick) => State::Running { pid: *pid, ticks: ticks + 1 },
            (State::Running { ticks, .. }, Event::Stop) => State::Stopped(*ticks as i32),
            (from, event) => return Err(TransitionError::InvalidTransition { from: from.clone(), event }),
        };
        let old = std::mem::replace(&mut self.state, next);
        self.history.push(old);
        Ok(&self.state)
    }
}

struct Registry { machines: HashMap<String, Machine> }

impl Registry {
    fn send(&mut self, name: &str, event: Event) -> Result<(), TransitionError> {
        let machine = self.machines.get_mut(name).ok_or_else(|| TransitionError::Unknown(name.to_string()))?;
        let state = machine.handle(event)?;
        println!("{} -> {:?}", name, state);
        Ok(())
    }
}

fn main() {
    let mut reg = Registry { machines: HashMap::new() };
    reg.machines.insert("web".to_string(), Machine::new());
    reg.machines.entry("db".into()).or_insert_with(Machine::new);
    let script = [("web", Event::Start), ("web", Event::Tick), ("db", Event::Tick), ("web", Event::Tick), ("web", Event::Stop), ("cache", Event::Start)];
    for (name, event) in script.iter() {
        if let Err(e) = reg.send(name, *event) {
            println!("error: {}", e);
        }
    }
    let web = &reg.machines["web"];
    println!("{:?}", web.history);
    println!("{:?}", web.state);
}
