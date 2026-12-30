mod model {
    #[derive(Debug, Clone, PartialEq)]
    pub enum Status {
        Active,
        Closed { reason: String },
    }
    #[derive(Debug, Clone)]
    pub struct Account {
        pub id: u32,
        pub owner: String,
        pub balance: i64,
        pub status: Status,
    }
}
mod bank {
    use super::model::{Account, Status};
    use std::collections::HashMap;
    #[derive(Debug, PartialEq)]
    pub enum BankError {
        NoSuch(u32),
        Low { need: i64, have: i64 },
        Closed,
    }
    pub struct Bank {
        accounts: HashMap<u32, Account>,
        next: u32,
    }
    impl Bank {
        pub fn new() -> Bank {
            Bank {
                accounts: HashMap::new(),
                next: 1,
            }
        }
        pub fn open(&mut self, owner: &str) -> u32 {
            let id = self.next;
            self.next += 1;
            self.accounts.insert(
                id,
                Account {
                    id,
                    owner: owner.to_string(),
                    balance: 0,
                    status: Status::Active,
                },
            );
            id
        }
        fn find(&mut self, id: u32) -> Result<&mut Account, BankError> {
            let a = self.accounts.get_mut(&id).ok_or(BankError::NoSuch(id))?;
            if a.status != Status::Active {
                return Err(BankError::Closed);
            }
            Ok(a)
        }
        pub fn add(&mut self, id: u32, n: i64) -> Result<i64, BankError> {
            let a = self.find(id)?;
            a.balance += n;
            Ok(a.balance)
        }
        pub fn take(&mut self, id: u32, n: i64) -> Result<i64, BankError> {
            let a = self.find(id)?;
            if a.balance < n {
                return Err(BankError::Low {
                    need: n,
                    have: a.balance,
                });
            }
            a.balance -= n;
            Ok(a.balance)
        }
        pub fn close(&mut self, id: u32, why: &str) -> Result<(), BankError> {
            self.find(id)?.status = Status::Closed { reason: why.into() };
            Ok(())
        }
        pub fn get(&self, id: u32) -> Option<&Account> {
            self.accounts.get(&id)
        }
    }
}
use bank::{Bank, BankError};
fn main() {
    let mut b = Bank::new();
    let a = b.open("ann");
    let c = b.open("bob");
    println!("{:?} {:?}", b.add(a, 100), b.take(a, 30));
    println!("{:?}", b.take(c, 1));
    println!("{:?}", b.take(9, 1));
    b.close(c, "moved").unwrap();
    println!("{:?}", b.add(c, 5));
    if let Some(x) = b.get(c) {
        if let model::Status::Closed { reason } = &x.status {
            println!("{} {} {}", x.id, x.owner, reason);
        }
    }
    match b.take(a, 1000) {
        Err(BankError::Low { need, have }) => println!("{need} {have}"),
        r => println!("{:?}", r),
    }
}
