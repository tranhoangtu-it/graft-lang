#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum State { Idle, Connecting { attempt: u8 }, Connected, Failed }

#[derive(Debug, Clone, Copy)]
enum Input { Connect, Success, Timeout, Disconnect }

impl State {
    fn next(self, input: Input) -> Option<State> {
        use State::*;
        match (self, input) {
            (Idle, Input::Connect) => Some(Connecting { attempt: 1 }),
            (Connecting { .. }, Input::Success) => Some(Connected),
            (Connecting { attempt }, Input::Timeout) if attempt < 3 => Some(Connecting { attempt: attempt + 1 }),
            (Connecting { .. }, Input::Timeout) => Some(Failed),
            (Connected, Input::Disconnect) | (Failed, Input::Disconnect) => Some(Idle),
            _ => None,
        }
    }
    fn is_terminal(&self) -> bool { matches!(self, State::Failed) }
}

fn main() {
    let inputs = [Input::Connect, Input::Timeout, Input::Timeout, Input::Connect, Input::Timeout, Input::Disconnect, Input::Connect, Input::Success];
    let mut state = State::Idle;
    for (i, input) in inputs.iter().enumerate() {
        match state.next(*input) {
            Some(next) => {
                println!("{i}: {state:?} --{input:?}--> {next:?}{}", if next.is_terminal() { " (terminal)" } else { "" });
                state = next;
            }
            None => println!("{i}: {input:?} ignored in {state:?}"),
        }
    }
    let ok = matches!(state, State::Connected | State::Idle);
    println!("{}", ok);
    let deep = matches!(State::Connecting { attempt: 2 }, State::Connecting { attempt } if attempt > 1);
    println!("{}", deep);
    println!("{:#?}", State::Connecting { attempt: 2 });
}
