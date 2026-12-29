use std::collections::BTreeMap;
use std::fmt;

type AccountId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Kind {
    Checking,
    Savings,
}

#[derive(Debug, Clone)]
struct Account {
    id: AccountId,
    owner: String,
    balance: i64,
    kind: Kind,
    history: Vec<Transaction>,
}

#[derive(Debug, Clone, PartialEq)]
enum Transaction {
    Deposit(i64),
    Withdraw(i64),
    TransferIn { from: AccountId, amount: i64 },
    TransferOut { to: AccountId, amount: i64 },
}

#[derive(Debug, PartialEq)]
enum BankError {
    NoSuchAccount(AccountId),
    InsufficientFunds { needed: i64, available: i64 },
    SameAccount,
}

impl fmt::Display for BankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            BankError::NoSuchAccount(id) => write!(f, "no account #{}", id),
            BankError::InsufficientFunds { needed, available } => {
                write!(f, "need {} but only {} available", needed, available)
            }
            BankError::SameAccount => write!(f, "cannot transfer to the same account"),
        }
    }
}

impl std::error::Error for BankError {}

type BankResult<T> = Result<T, BankError>;

#[derive(Default)]
struct Bank {
    accounts: BTreeMap<AccountId, Account>,
    next_id: AccountId,
}

impl Bank {
    fn open(&mut self, owner: impl Into<String>, kind: Kind) -> AccountId {
        self.next_id += 1;
        let id = self.next_id;
        self.accounts.insert(
            id,
            Account { id, owner: owner.into(), balance: 0, kind, history: vec![] },
        );
        id
    }

    fn account(&self, id: AccountId) -> BankResult<&Account> {
        self.accounts.get(&id).ok_or(BankError::NoSuchAccount(id))
    }

    fn account_mut(&mut self, id: AccountId) -> BankResult<&mut Account> {
        self.accounts.get_mut(&id).ok_or(BankError::NoSuchAccount(id))
    }

    fn deposit(&mut self, id: AccountId, amount: i64) -> BankResult<i64> {
        let acc = self.account_mut(id)?;
        acc.balance += amount;
        acc.history.push(Transaction::Deposit(amount));
        Ok(acc.balance)
    }

    fn withdraw(&mut self, id: AccountId, amount: i64) -> BankResult<i64> {
        let acc = self.account_mut(id)?;
        if acc.balance < amount {
            return Err(BankError::InsufficientFunds { needed: amount, available: acc.balance });
        }
        acc.balance -= amount;
        acc.history.push(Transaction::Withdraw(amount));
        Ok(acc.balance)
    }

    fn transfer(&mut self, from: AccountId, to: AccountId, amount: i64) -> BankResult<()> {
        if from == to {
            return Err(BankError::SameAccount);
        }
        self.account(to)?;
        {
            let src = self.account_mut(from)?;
            if src.balance < amount {
                return Err(BankError::InsufficientFunds { needed: amount, available: src.balance });
            }
            src.balance -= amount;
            src.history.push(Transaction::TransferOut { to, amount });
        }
        let dst = self.account_mut(to)?;
        dst.balance += amount;
        dst.history.push(Transaction::TransferIn { from, amount });
        Ok(())
    }

    fn total(&self) -> i64 {
        self.accounts.values().map(|a| a.balance).sum()
    }
}

fn main() -> Result<(), BankError> {
    let mut bank = Bank::default();
    let alice = bank.open("Alice", Kind::Checking);
    let bob = bank.open(String::from("Bob"), Kind::Savings);
    println!("{}", bank.deposit(alice, 500)?);
    println!("{}", bank.deposit(bob, 50)?);
    println!("{}", bank.withdraw(alice, 120)?);
    bank.transfer(alice, bob, 200)?;
    println!("{} {}", bank.account(alice)?.balance, bank.account(bob)?.balance);
    println!("{:?}", bank.withdraw(bob, 1000));
    println!("{:?}", bank.transfer(alice, alice, 1));
    println!("{}", bank.transfer(alice, 9, 1).unwrap_err());
    println!("{}", bank.transfer(alice, bob, 100000).unwrap_err());
    for (id, acc) in &bank.accounts {
        println!("#{} {} {:?} {}", id, acc.owner, acc.kind, acc.balance);
        for t in &acc.history {
            println!("   {:?}", t);
        }
    }
    println!("total {}", bank.total());
    let a = bank.account(alice)?;
    let incoming = a.history.iter().filter(|t| matches!(t, Transaction::TransferIn { .. })).count();
    println!("{} {} {}", a.id, a.history.len(), incoming);
    Ok(())
}