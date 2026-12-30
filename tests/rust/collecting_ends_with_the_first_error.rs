// A `collect` into a `Result` or an `Option` ends with the first value that went wrong, and asks
// for nothing after it: a source that stays at its error would never end. And what
// `#[derive(Default)]` gives for arrays has all of their elements.
use std::collections::VecDeque;
use std::iter::Peekable;
use std::str::Chars;

struct Lexer<'a> {
    chars: Peekable<Chars<'a>>,
}

impl Iterator for Lexer<'_> {
    type Item = Result<char, String>;

    fn next(&mut self) -> Option<Self::Item> {
        let &c = self.chars.peek()?;
        Some(match c {
            'a'..='z' | '+' => {
                self.chars.next();
                Ok(c)
            }
            other => Err(format!("unexpected `{other}`")),
        })
    }
}

fn read(text: &str) -> Result<Vec<char>, String> {
    Lexer { chars: text.chars().peekable() }.collect()
}

struct Countdown(i32);

impl Iterator for Countdown {
    type Item = Option<i32>;

    fn next(&mut self) -> Option<Option<i32>> {
        self.0 -= 1;
        println!("asked for {}", self.0);
        Some(if self.0 > 0 { Some(self.0) } else { None })
    }
}

const SIZE: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Board([[u32; SIZE]; SIZE]);

#[derive(Debug, Default)]
struct Pair([u8; 3], String);

// A type that leads to itself, asked for a function that types of the program have as well.
struct Queue<T> {
    items: VecDeque<T>,
}

impl<T> Queue<T> {
    fn pop_front(&mut self) -> Option<T> {
        self.items.pop_front()
    }
}

impl<T> Drop for Queue<T> {
    fn drop(&mut self) {
        let mut count = 0;
        while self.pop_front().is_some() {
            count += 1;
        }
        println!("{count} left");
    }
}

fn main() {
    println!("{:?}", read("a+b"));
    println!("{:?}", read("a?b"));
    println!("{:?}", Countdown(3).collect::<Option<Vec<i32>>>());
    println!("{:?}", Lexer { chars: "a+b".chars().peekable() }.collect::<Result<String, _>>());
    println!("{:?}", Lexer { chars: "a+B".chars().peekable() }.collect::<Result<String, _>>());
    println!("{:?}", Countdown(2).collect::<Option<VecDeque<i32>>>());

    let mut board = Board::default();
    board.0[1][0] = 5;
    println!("{board:?} {}", board == Board::default());
    let mut pair = Pair::default();
    pair.0[2] = 7;
    pair.1.push('x');
    println!("{pair:?}");

    let mut queue = Queue { items: VecDeque::from([1, 2, 3]) };
    println!("{:?}", queue.pop_front());
}
