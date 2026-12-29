// Types with functions of their own: a bank, a matrix, a linked list and a small machine.
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Deposit(i64),
    Withdraw(i64),
    Transfer { to: usize, amount: i64 },
}

#[derive(Debug, Clone)]
struct Account {
    owner: String,
    balance: i64,
    history: Vec<String>,
}

impl Account {
    fn new(owner: &str) -> Self {
        Self { owner: owner.to_string(), balance: 0, history: Vec::new() }
    }

    fn change(&mut self, by: i64) -> Result<i64, String> {
        if self.balance + by < 0 {
            return Err(format!("{} has only {}", self.owner, self.balance));
        }
        self.balance += by;
        self.history.push(format!("{}", by));
        Ok(self.balance)
    }
}

struct Matrix {
    rows: usize,
    cols: usize,
    data: Vec<f64>,
}

impl Matrix {
    fn zeros(rows: usize, cols: usize) -> Matrix {
        Matrix { rows, cols, data: vec![0.0; rows * cols] }
    }

    fn identity(n: usize) -> Matrix {
        let mut m = Matrix::zeros(n, n);
        for i in 0..n {
            m.set(i, i, 1.0);
        }
        m
    }

    fn at(&self, r: usize, c: usize) -> f64 {
        self.data[r * self.cols + c]
    }

    fn set(&mut self, r: usize, c: usize, x: f64) {
        self.data[r * self.cols + c] = x;
    }

    fn times(&self, other: &Matrix) -> Matrix {
        let mut out = Matrix::zeros(self.rows, other.cols);
        for r in 0..self.rows {
            for c in 0..other.cols {
                let sum: f64 = (0..self.cols).map(|k| self.at(r, k) * other.at(k, c)).sum();
                out.set(r, c, sum);
            }
        }
        out
    }

    fn show(&self) {
        for row in self.data.chunks(self.cols) {
            let line: Vec<String> = row.iter().map(|x| format!("{:6.2}", x)).collect();
            println!("{}", line.join(" "));
        }
    }
}

struct Node {
    value: i32,
    next: Option<Box<Node>>,
}

struct List {
    head: Option<Box<Node>>,
    len: usize,
}

impl List {
    fn new() -> Self {
        List { head: None, len: 0 }
    }

    fn push(&mut self, value: i32) {
        let old = self.head.take();
        self.head = Some(Box::new(Node { value, next: old }));
        self.len += 1;
    }

    fn pop(&mut self) -> Option<i32> {
        match self.head.take() {
            None => None,
            Some(node) => {
                self.head = node.next;
                self.len -= 1;
                Some(node.value)
            }
        }
    }

    fn values(&self) -> Vec<i32> {
        let mut out = Vec::new();
        let mut at = &self.head;
        while let Some(node) = at {
            out.push(node.value);
            at = &node.next;
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum State {
    Idle,
    Running(u32),
    Done,
}

impl State {
    fn next(self) -> State {
        match self {
            State::Idle => State::Running(1),
            State::Running(n) if n >= 3 => State::Done,
            State::Running(n) => State::Running(n + 1),
            State::Done => State::Done,
        }
    }
}

const RATES: [(&str, f64); 3] = [("vn", 0.1), ("us", 0.07), ("jp", 0.08)];
static GREETING: &str = "hello";

fn main() {
    let mut accounts = vec![Account::new("ann"), Account::new("bob")];
    let steps = vec![
        (0, Kind::Deposit(100)),
        (1, Kind::Withdraw(5)),
        (0, Kind::Transfer { to: 1, amount: 30 }),
        (1, Kind::Withdraw(10)),
    ];
    for (who, step) in &steps {
        let result = match step {
            Kind::Deposit(n) => accounts[*who].change(*n),
            Kind::Withdraw(n) => accounts[*who].change(-n),
            Kind::Transfer { to, amount } => {
                match accounts[*who].change(-amount) {
                    Ok(_) => accounts[*to].change(*amount),
                    Err(e) => Err(e),
                }
            }
        };
        match result {
            Ok(b) => println!("ok {b}"),
            Err(e) => println!("failed: {e}"),
        }
    }
    println!("{:?}", accounts[1].history);

    let mut m = Matrix::identity(2);
    m.set(0, 1, 2.5);
    m.times(&m).show();

    let mut list = List::new();
    for i in 1..=4 {
        list.push(i * i);
    }
    println!("{:?} {:?} {}", list.pop(), list.values(), list.len);

    let mut s = State::Idle;
    let mut seen: HashMap<State, usize> = HashMap::new();
    for _ in 0..7 {
        *seen.entry(s).or_insert(0) += 1;
        s = s.next();
    }
    println!("{:?} {:?} {}", s, seen.get(&State::Done), seen.len());
    let total: f64 = RATES.iter().map(|(_, r)| r).sum();
    println!("{GREETING} {:.2} {}", total, RATES.iter().find(|(n, _)| *n == "jp").unwrap().1);
}
