use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
enum TransactionKind {
    Deposit,
    Withdrawal,
    Transfer { to: u32 },
}

#[derive(Debug, Clone)]
struct Transaction {
    kind: TransactionKind,
    amount: f64,
}

#[derive(Debug)]
enum BankError {
    InsufficientFunds { needed: f64, available: f64 },
    AccountNotFound(u32),
    InvalidAmount,
}

impl fmt::Display for BankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BankError::InsufficientFunds { needed, available } => {
                write!(f, "Insufficient funds: needed {:.2}, available {:.2}", needed, available)
            }
            BankError::AccountNotFound(id) => write!(f, "Account {} not found", id),
            BankError::InvalidAmount => write!(f, "Invalid amount"),
        }
    }
}

impl std::error::Error for BankError {}

#[derive(Debug, Clone)]
struct Account {
    id: u32,
    owner: String,
    balance: f64,
    history: Vec<Transaction>,
}

impl Account {
    fn new(id: u32, owner: &str) -> Self {
        Self { id, owner: owner.to_string(), balance: 0.0, history: Vec::new() }
    }

    fn deposit(&mut self, amount: f64) -> Result<f64, BankError> {
        if amount <= 0.0 {
            return Err(BankError::InvalidAmount);
        }
        self.balance += amount;
        self.history.push(Transaction { kind: TransactionKind::Deposit, amount });
        Ok(self.balance)
    }

    fn withdraw(&mut self, amount: f64) -> Result<f64, BankError> {
        if amount > self.balance {
            return Err(BankError::InsufficientFunds { needed: amount, available: self.balance });
        }
        self.balance -= amount;
        self.history.push(Transaction { kind: TransactionKind::Withdrawal, amount });
        Ok(self.balance)
    }
}

#[derive(Default)]
struct Bank {
    accounts: HashMap<u32, Account>,
    next_id: u32,
}

impl Bank {
    fn new() -> Self {
        Bank { accounts: HashMap::new(), next_id: 1 }
    }

    fn open(&mut self, owner: &str) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.accounts.insert(id, Account::new(id, owner));
        id
    }

    fn get_mut(&mut self, id: u32) -> Result<&mut Account, BankError> {
        self.accounts.get_mut(&id).ok_or(BankError::AccountNotFound(id))
    }

    fn transfer(&mut self, from: u32, to: u32, amount: f64) -> Result<(), BankError> {
        if !self.accounts.contains_key(&to) {
            return Err(BankError::AccountNotFound(to));
        }
        let source = self.get_mut(from)?;
        source.withdraw(amount)?;
        source.history.pop();
        source.history.push(Transaction { kind: TransactionKind::Transfer { to }, amount });
        self.get_mut(to)?.deposit(amount)?;
        Ok(())
    }
}

fn main() {
    let mut bank = Bank::new();
    let alice = bank.open("Alice");
    let bob = bank.open("Bob");
    bank.get_mut(alice).unwrap().deposit(100.0).unwrap();
    match bank.transfer(alice, bob, 30.5) {
        Ok(()) => println!("Transfer ok"),
        Err(e) => println!("Error: {}", e),
    }
    if let Err(e) = bank.transfer(alice, bob, 1000.0) {
        println!("Error: {}", e);
        println!("{:?}", e);
    }
    if let Err(e) = bank.transfer(alice, 99, 1.0) {
        println!("Error: {}", e);
    }
    let mut ids: Vec<_> = bank.accounts.keys().copied().collect();
    ids.sort();
    for id in ids {
        let account = &bank.accounts[&id];
        println!("{:<10} {:>10.2}", account.owner, account.balance);
        println!("{:#?}", account);
    }
    let d = Bank::default();
    println!("{}", d.next_id);
}
