use std::rc::Rc;
use std::cell::{Cell, RefCell};
trait Logger { fn log(&self, msg: &str); fn lines(&self) -> usize; }
struct MemLogger { lines: RefCell<Vec<String>>, prefix: String }
struct NullLogger { count: Cell<usize> }
impl Logger for MemLogger { fn log(&self, msg: &str) { let n = self.lines.borrow().len(); self.lines.borrow_mut().push(format!("{}{:02} {}", self.prefix, n, msg)); } fn lines(&self) -> usize { self.lines.borrow().len() } }
impl Logger for NullLogger { fn log(&self, _: &str) { self.count.set(self.count.get() + 1); } fn lines(&self) -> usize { self.count.get() } }
struct Account { id: u32, balance: i64, log: Rc<dyn Logger> }
#[derive(Debug, PartialEq)] enum BankError { Insufficient { need: i64, have: i64 }, NoAccount(u32) }
impl Account { fn withdraw(&mut self, n: i64) -> Result<i64, BankError> { if n > self.balance { self.log.log(&format!("refused {n} from {}", self.id)); return Err(BankError::Insufficient { need: n, have: self.balance }); } self.balance -= n; self.log.log(&format!("took {n} from {}", self.id)); Ok(self.balance) } }
struct Bank { accounts: Vec<Account>, log: Rc<dyn Logger> }
impl Bank {
    fn new(log: Rc<dyn Logger>) -> Self { Bank { accounts: Vec::new(), log } }
    fn open(&mut self, balance: i64) -> u32 { let id = self.accounts.len() as u32 + 1; self.accounts.push(Account { id, balance, log: Rc::clone(&self.log) }); self.log.log(&format!("open {id}")); id }
    fn find(&mut self, id: u32) -> Result<&mut Account, BankError> { self.accounts.iter_mut().find(|a| a.id == id).ok_or(BankError::NoAccount(id)) }
    fn transfer(&mut self, from: u32, to: u32, n: i64) -> Result<(), BankError> { self.find(to)?; self.find(from)?.withdraw(n)?; self.find(to)?.balance += n; Ok(()) }
}
fn main() {
    let mem = Rc::new(MemLogger { lines: RefCell::new(vec![]), prefix: "#".to_string() });
    let mut bank = Bank::new(mem.clone());
    let (a, b) = (bank.open(100), bank.open(5));
    println!("{:?} {:?} {:?}", bank.transfer(a, b, 60), bank.transfer(a, b, 60), bank.transfer(a, 9, 1));
    println!("{} {}", bank.accounts[0].balance, bank.accounts[1].balance);
    for l in mem.lines.borrow().iter() { println!("{l}"); }
    println!("{} {}", Rc::strong_count(&mem), mem.lines());
    let quiet = Rc::new(NullLogger { count: Cell::new(0) });
    let mut other = Bank::new(quiet.clone()); other.open(1); other.open(2);
    println!("{} {}", quiet.lines(), quiet.count.get());
    drop(bank); println!("{}", Rc::strong_count(&mem));
}