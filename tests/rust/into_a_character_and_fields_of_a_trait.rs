// Characters that `into` makes, written and pushed; types of a trait in the fields of a struct.
use std::fmt::{self, Write};

#[derive(Debug, Clone, Copy)]
enum Cell {
    Empty,
    Ash,
}

impl From<Cell> for char {
    fn from(c: Cell) -> char {
        match c {
            Cell::Empty => '.',
            Cell::Ash => '~',
        }
    }
}

struct Row(Vec<Cell>);

impl fmt::Display for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for &c in &self.0 {
            f.write_char(c.into())?;
        }
        f.write_char(Cell::Ash.into())
    }
}

trait Monoid {
    type Value: Clone + fmt::Debug;
    const NAME: &'static str;
    fn identity() -> Self::Value;
    fn combine(a: &Self::Value, b: &Self::Value) -> Self::Value;
}

struct Sum;
struct Concat;

impl Monoid for Sum {
    type Value = i64;
    const NAME: &'static str = "sum";
    fn identity() -> i64 {
        0
    }
    fn combine(a: &i64, b: &i64) -> i64 {
        a + b
    }
}

impl Monoid for Concat {
    type Value = String;
    const NAME: &'static str = "concat";
    fn identity() -> String {
        String::new()
    }
    fn combine(a: &String, b: &String) -> String {
        format!("{a}{b}")
    }
}

struct Tree<M: Monoid> {
    values: Vec<M::Value>,
    last: Option<M::Value>,
}

impl<M: Monoid> Tree<M> {
    fn new(values: Vec<M::Value>) -> Self {
        let last = values.last().cloned();
        Tree { values, last }
    }

    fn all(&self) -> M::Value {
        self.values.iter().fold(M::identity(), |a, b| M::combine(&a, b))
    }
}

fn main() {
    println!("{}", Row(vec![Cell::Empty, Cell::Ash]));
    let mut text = String::new();
    for c in [Cell::Empty, Cell::Ash] {
        text.push(c.into());
        text.write_char(c.into()).unwrap();
    }
    text.insert(0, Cell::Ash.into());
    // A byte becomes the character with its number, not a byte of the text.
    text.push(200u8.into());
    let accent: u8 = 233;
    text.push(accent.into());
    println!("{text} {}", text.len());

    let numbers: Tree<Sum> = Tree::new(vec![1, 2, 3]);
    let words = Tree::<Concat>::new(vec!["a".to_string(), "bc".to_string()]);
    println!("{} {} {:?}", Sum::NAME, numbers.all(), numbers.last);
    println!("{} {} {:?}", Concat::NAME, words.all(), words.last);
}
