//! Two functions can each have declarations of the same name inside.
#![allow(dead_code)]

fn depth(tree: &[Vec<usize>]) -> usize {
    fn go(tree: &[Vec<usize>], at: usize) -> usize {
        1 + tree[at].iter().map(|k| go(tree, *k)).max().unwrap_or(0)
    }
    go(tree, 0)
}

fn count(tree: &[Vec<usize>]) -> usize {
    const START: usize = 1;
    #[derive(Debug, Default)]
    struct State {
        go: usize,
        seen: Vec<usize>,
    }
    impl State {
        fn add(&mut self, n: usize) {
            self.go += n;
            self.seen.push(n);
        }
    }
    fn go(tree: &[Vec<usize>], at: usize, state: &mut State) {
        state.add(at);
        for k in &tree[at] {
            go(tree, *k, state);
        }
    }
    let mut state = State {
        go: START,
        seen: Vec::new(),
    };
    go(tree, 0, &mut state);
    println!("{:?}", state.seen);
    state.go
}

fn lines(text: &str) -> usize {
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum State {
        Outside,
        Inside(usize),
    }
    let mut state = State::Outside;
    let mut n = 0;
    for c in text.chars() {
        state = match (state, c) {
            (State::Outside, '"') => State::Inside(1),
            (State::Inside(k), '"') => {
                n += k;
                State::Outside
            }
            (State::Inside(k), _) => State::Inside(k + 1),
            (s, _) => s,
        };
    }
    n
}

fn go(n: usize) -> usize {
    n * 100
}

fn main() {
    let tree = vec![vec![1, 2], vec![3], vec![], vec![]];
    println!("{} {}", depth(&tree), count(&tree));
    println!("{} {}", lines("a \"bc\" d \"e\""), go(2));
}
