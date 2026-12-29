// Traffic light and vending machine as state objects held in a struct
trait State {
    fn on_coin(self: Box<Self>, m: &mut Machine, cents: u32) -> Box<dyn State>;
    fn on_select(self: Box<Self>, m: &mut Machine, item: &str) -> Box<dyn State>;
    fn name(&self) -> String;
}

struct Machine { stock: Vec<(String, u32, u32)>, till: u32, log: Vec<String> }

struct Idle;
struct HasMoney { cents: u32 }
struct OutOfOrder { reason: String }

impl State for Idle {
    fn on_coin(self: Box<Self>, m: &mut Machine, cents: u32) -> Box<dyn State> {
        m.log.push(format!("first coin {}", cents));
        Box::new(HasMoney { cents })
    }
    fn on_select(self: Box<Self>, m: &mut Machine, _item: &str) -> Box<dyn State> {
        m.log.push("insert a coin first".to_string());
        self
    }
    fn name(&self) -> String { "Idle".into() }
}

impl State for HasMoney {
    fn on_coin(mut self: Box<Self>, _m: &mut Machine, cents: u32) -> Box<dyn State> {
        self.cents += cents;
        self
    }
    fn on_select(self: Box<Self>, m: &mut Machine, item: &str) -> Box<dyn State> {
        match m.stock.iter_mut().find(|(n, _, _)| n == item) {
            None => { m.log.push(format!("no {}", item)); self }
            Some((_, price, left)) => {
                if *left == 0 {
                    return Box::new(OutOfOrder { reason: format!("{} sold out", item) });
                }
                if self.cents < *price {
                    m.log.push(format!("{} more", *price - self.cents));
                    return self;
                }
                *left -= 1;
                m.till += *price;
                let change = self.cents - *price;
                m.log.push(format!("{} with {} back", item, change));
                Box::new(Idle)
            }
        }
    }
    fn name(&self) -> String { format!("HasMoney({})", self.cents) }
}

impl State for OutOfOrder {
    fn on_coin(self: Box<Self>, m: &mut Machine, cents: u32) -> Box<dyn State> { m.log.push(format!("{} returned", cents)); self }
    fn on_select(self: Box<Self>, _m: &mut Machine, _item: &str) -> Box<dyn State> { self }
    fn name(&self) -> String { format!("OutOfOrder: {}", self.reason) }
}

struct Vending { state: Option<Box<dyn State>>, machine: Machine }

impl Vending {
    fn coin(&mut self, cents: u32) {
        let state = self.state.take().unwrap();
        self.state = Some(state.on_coin(&mut self.machine, cents));
    }
    fn select(&mut self, item: &str) {
        if let Some(state) = self.state.take() {
            self.state = Some(state.on_select(&mut self.machine, item));
        }
    }
    fn show(&self) {
        println!("{}", self.state.as_ref().map(|s| s.name()).unwrap_or_default());
    }
}

fn main() {
    let machine = Machine { stock: vec![("tea".to_string(), 120, 2), ("cola".to_string(), 200, 0)], till: 0, log: vec![] };
    let mut v = Vending { state: Some(Box::new(Idle)), machine };
    v.select("tea"); v.show();
    v.coin(100); v.show();
    v.select("tea"); v.show();
    v.coin(50); v.show();
    v.select("tea"); v.show();
    v.coin(200); v.select("water"); v.show();
    v.select("cola"); v.show();
    v.coin(5); v.select("tea"); v.show();
    for l in &v.machine.log { println!("- {}", l); }
    println!("till {} stock {:?}", v.machine.till, v.machine.stock);
}

