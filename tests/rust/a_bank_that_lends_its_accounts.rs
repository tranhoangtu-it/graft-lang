use std::collections::*;

#[derive(Debug, Default, Clone)]
struct Acc {
    id: u32,
    bal: i64,
    log: Vec<String>,
}
#[derive(Debug)]
enum Err {
    NoAcc(u32),
    Low { need: i64, have: i64 },
}

#[derive(Default)]
struct Bank {
    accs: Vec<Acc>,
    by: HashMap<u32, usize>,
    fees: i64,
}
impl Bank {
    fn open(&mut self, id: u32) -> &mut Acc {
        let at = *self.by.entry(id).or_insert_with(|| self.accs.len());
        if at == self.accs.len() {
            self.accs.push(Acc {
                id,
                ..Default::default()
            });
        }
        &mut self.accs[at]
    }
    fn acc(&mut self, id: u32) -> Result<&mut Acc, Err> {
        match self.by.get(&id) {
            Some(&i) => Ok(&mut self.accs[i]),
            None => Err(Err::NoAcc(id)),
        }
    }
    fn acc2(&mut self, id: u32) -> Option<&mut Acc> {
        let i = *self.by.get(&id)?;
        self.accs.get_mut(i)
    }
    fn draw(&mut self, id: u32, n: i64) -> Result<i64, Err> {
        let a = self.acc(id)?;
        if a.bal < n {
            return Err(Err::Low {
                need: n,
                have: a.bal,
            });
        }
        a.bal -= n;
        a.log.push(format!("-{}", n));
        let left = a.bal;
        self.fees += 1;
        Ok(left)
    }
    fn send(&mut self, from: u32, to: u32, n: i64) -> Result<(), Err> {
        self.acc(to)?;
        self.draw(from, n)?;
        let t = self.acc(to)?;
        t.bal += n;
        t.log.push(format!("+{}", n));
        Ok(())
    }
    fn richest(&mut self) -> Option<&mut Acc> {
        self.accs.iter_mut().max_by_key(|a| a.bal)
    }
    fn each(&mut self, f: impl Fn(&mut Acc)) {
        for a in &mut self.accs {
            f(a);
        }
    }
}

fn main() {
    let mut b = Bank::default();
    b.open(1).bal = 100;
    b.open(2).log.push("new".into());
    b.open(1).bal += 5;
    println!("{:?}", b.send(1, 2, 30));
    println!("{:?}", b.send(1, 3, 30));
    println!("{:?}", b.send(2, 1, 31));
    match b.draw(1, 75) {
        Ok(0) => println!("empty now"),
        Ok(n) => println!("left {}", n),
        Err(e) => println!("{:?}", e),
    }
    match b.draw(1, 1) {
        Ok(0) => println!("empty now"),
        Ok(n) => println!("left {}", n),
        Err(Err::Low { need, have: 0 }) => println!("need {}", need),
        Err(e) => println!("{:?}", e),
    }
    if let Some(a) = b.richest() {
        a.bal *= 2;
        a.log.clear();
    }
    if let Some(Acc { bal: 60, id, .. }) = b.acc2(2) {
        *id = 20;
        println!("sixty");
    }
    b.each(|a| {
        a.bal += 1;
        a.log.push(a.id.to_string());
    });
    println!("{:?} {}", b.accs, b.fees);
    println!("{:?}", b.acc2(9).is_none());
    if let Ok(a) = b.acc(1) {
        std::mem::swap(&mut a.log, &mut vec!["swapped".to_string()]);
    }
    let last = b
        .accs
        .last_mut()
        .map(|a| {
            a.bal = 0;
            a.id
        })
        .unwrap_or(0);
    println!("{} {:?}", last, b.accs);
}
