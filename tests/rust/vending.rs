const COINS: [u32; 4] = [100, 25, 10, 5];

#[derive(Debug, Clone)]
struct Slot {
    code: &'static str,
    label: &'static str,
    price: u32,
    stock: u8,
}

#[derive(Debug)]
enum State {
    Idle,
    Collecting { credit: u32 },
    OutOfOrder,
}

enum Event<'a> {
    Coin(u32),
    Select(&'a str),
    Refund,
    Jam,
}

struct Machine {
    slots: Vec<Slot>,
    state: State,
    bank: u32,
}

fn make_change(mut amount: u32) -> Vec<u32> {
    let mut coins = Vec::new();
    for &c in &COINS {
        while amount >= c {
            amount -= c;
            coins.push(c);
        }
    }
    coins
}

impl Machine {
    fn handle(&mut self, event: Event) -> String {
        let credit = match self.state {
            State::OutOfOrder => return "out of order".to_string(),
            State::Idle => 0,
            State::Collecting { credit } => credit,
        };
        match event {
            Event::Coin(c) if COINS.contains(&c) => {
                self.state = State::Collecting { credit: credit + c };
                format!("credit {}", credit + c)
            }
            Event::Coin(c) => format!("rejected coin {c}"),
            Event::Select(code) => {
                let Some(slot) = self.slots.iter_mut().find(|s| s.code == code) else {
                    return format!("no slot {code}");
                };
                if slot.stock == 0 {
                    return format!("{} sold out", slot.label);
                }
                if credit < slot.price {
                    return format!("need {} more", slot.price - credit);
                }
                slot.stock -= 1;
                self.bank += slot.price;
                self.state = State::Idle;
                format!("dispensed {}, change {:?}", slot.label, make_change(credit - slot.price))
            }
            Event::Refund => {
                self.state = State::Idle;
                format!("refunded {:?}", make_change(credit))
            }
            Event::Jam => {
                self.state = State::OutOfOrder;
                format!("jammed, holding {credit}")
            }
        }
    }
}

fn main() {
    let slots = vec![
        Slot { code: "A1", label: "cola", price: 135, stock: 1 },
        Slot { code: "B2", label: "chips", price: 90, stock: 3 },
        Slot { code: "C3", label: "gum", price: 45, stock: 0 },
    ];
    let mut m = Machine { slots, state: State::Idle, bank: 0 };

    use Event::*;
    let script = [
        Coin(100), Select("A1"), Coin(3), Coin(100), Select("A1"), Coin(100), Select("A1"),
        Select("C3"), Select("Z9"), Refund, Coin(100), Select("B2"), Coin(25), Jam, Coin(5),
    ];
    for event in script {
        let reply = m.handle(event);
        println!("{reply:<40} [{:?}]", m.state);
    }
    println!("bank: {}", m.bank);
    for s in &m.slots {
        println!("{} {} x{}", s.code, s.label, s.stock);
    }
}
