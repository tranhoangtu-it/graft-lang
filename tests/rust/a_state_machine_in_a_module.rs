mod machine {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum State {
        Idle,
        Running { ticks: u32 },
        Paused(u32),
        Done,
    }

    #[derive(Debug, Clone, Copy)]
    pub enum Event {
        Start,
        Tick,
        Pause,
        Resume,
        Stop,
    }

    pub mod transitions {
        use super::{Event, State};

        pub fn next(state: State, event: Event) -> Result<State, String> {
            use Event::*;
            use State::*;
            match (state, event) {
                (Idle, Start) => Ok(Running { ticks: 0 }),
                (Running { ticks }, Tick) if ticks >= 2 => Ok(Done),
                (Running { ticks }, Tick) => Ok(Running { ticks: ticks + 1 }),
                (Running { ticks }, Pause) => Ok(Paused(ticks)),
                (Paused(ticks), Resume) => Ok(Running { ticks }),
                (_, Stop) => Ok(Done),
                (s, e) => Err(format!("{:?} does not go with {:?}", e, s)),
            }
        }
    }

    pub struct Machine {
        state: State,
        history: Vec<State>,
    }

    impl Machine {
        pub fn new() -> Self {
            Machine {
                state: State::Idle,
                history: vec![],
            }
        }
        pub fn fire(&mut self, event: Event) -> Result<(), String> {
            let next = transitions::next(self.state, event)?;
            self.history.push(self.state);
            self.state = next;
            Ok(())
        }
        pub fn state(&self) -> State {
            self.state
        }
        pub fn history(&self) -> &[State] {
            &self.history
        }
    }
}

use machine::Event;

fn main() {
    let mut m = machine::Machine::new();
    let events = [
        Event::Tick,
        Event::Start,
        Event::Tick,
        Event::Pause,
        Event::Resume,
        Event::Tick,
        Event::Tick,
        Event::Start,
    ];
    for e in events {
        match m.fire(e) {
            Ok(()) => println!("{:?} -> {:?}", e, m.state()),
            Err(why) => println!("error: {why}"),
        }
    }
    println!("{} {:?}", m.history().len(), m.history().last());
}
