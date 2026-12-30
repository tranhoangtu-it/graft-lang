// Elements with a `Cell` that were moved into another list are the elements themselves, so what is
// changed in them stays. A function that changes a counter and only reads the element is no change.
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};

#[derive(Debug)]
struct Account {
    id: u32,
    balance: Cell<i64>,
}

fn accounts(n: u32) -> Vec<Account> {
    (1..=n).map(|id| Account { id, balance: Cell::new(i64::from(id) * 10) }).collect()
}

struct Log {
    lines: RefCell<Vec<String>>,
    count: Cell<u32>,
}

fn note(log: &Log, a: &Account) {
    log.count.set(log.count.get() + 1);
    log.lines.borrow_mut().push(format!("{}={}", a.id, a.balance.get()));
}

struct Bank {
    accounts: Vec<Account>,
    log: Log,
    by_id: HashMap<u32, usize>,
}

impl Bank {
    fn note(&self, a: &Account) {
        note(&self.log, a);
    }
    fn report(&self) {
        for a in self.accounts.iter().skip(1) {
            self.note(a);
        }
        for a in self.accounts.iter().rev() {
            note(&self.log, a);
        }
        if let Some(a) = self.accounts.first() {
            self.note(a);
        }
    }
    fn pay(&self, id: u32, n: i64) -> Result<i64, String> {
        let at = *self.by_id.get(&id).ok_or_else(|| format!("no account {id}"))?;
        let balance = &self.accounts[at].balance;
        if balance.get() < n {
            return Err(format!("{id} has {}", balance.get()));
        }
        balance.set(balance.get() - n);
        Ok(balance.get())
    }
}

fn main() {
    let even: Vec<Account> = accounts(5).into_iter().filter(|a| a.id % 2 == 0).collect();
    for a in &even {
        a.balance.set(a.balance.get() * 2);
    }
    println!("{even:?}");
    let back: Vec<Account> = accounts(3).into_iter().rev().collect();
    back[0].balance.set(-1);
    println!("{back:?}");
    let first = accounts(2).into_iter().next().unwrap();
    first.balance.set(7);
    println!("{first:?}");
    let (poor, rich): (Vec<Account>, Vec<Account>) =
        accounts(4).into_iter().partition(|a| a.balance.get() < 25);
    for a in poor.iter() {
        a.balance.set(0);
    }
    rich[1].balance.set(99);
    println!("{poor:?} {rich:?}");
    let mut waiting: VecDeque<Account> = accounts(3).into();
    let a = waiting.pop_front().unwrap();
    a.balance.set(1);
    waiting.push_back(a);
    println!("{waiting:?}");

    let list = accounts(3);
    let by_id: HashMap<u32, usize> = list.iter().enumerate().map(|(i, a)| (a.id, i)).collect();
    let log = Log { lines: RefCell::new(Vec::new()), count: Cell::new(0) };
    let bank = Bank { accounts: list, log, by_id };
    println!("{:?} {:?} {:?}", bank.pay(2, 5), bank.pay(3, 50), bank.pay(9, 1));
    bank.report();
    println!("{} {:?}", bank.log.count.get(), bank.log.lines.borrow());
}
