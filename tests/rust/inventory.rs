use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
enum InventoryError {
    OutOfStock { item: String, requested: u32, available: u32 },
    UnknownItem(String),
    InvalidQuantity,
}

impl fmt::Display for InventoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InventoryError::OutOfStock { item, requested, available } => {
                write!(f, "not enough {}: requested {}, available {}", item, requested, available)
            }
            InventoryError::UnknownItem(name) => write!(f, "unknown item: {}", name),
            InventoryError::InvalidQuantity => write!(f, "invalid quantity"),
        }
    }
}

impl std::error::Error for InventoryError {}

#[derive(Debug, Clone)]
struct Item {
    name: String,
    quantity: u32,
    price: f64,
}

struct Inventory {
    items: HashMap<String, Item>,
    log: Vec<String>,
}

impl Inventory {
    fn new() -> Self {
        Inventory { items: HashMap::new(), log: Vec::new() }
    }

    fn add(&mut self, name: &str, quantity: u32, price: f64) -> Result<(), InventoryError> {
        if quantity == 0 {
            return Err(InventoryError::InvalidQuantity);
        }
        let entry = self.items.entry(name.to_string()).or_insert_with(|| Item {
            name: name.to_string(),
            quantity: 0,
            price,
        });
        entry.quantity += quantity;
        entry.price = price;
        self.log.push(format!("added {} x{}", name, quantity));
        Ok(())
    }

    fn remove(&mut self, name: &str, quantity: u32) -> Result<f64, InventoryError> {
        let item = self
            .items
            .get_mut(name)
            .ok_or_else(|| InventoryError::UnknownItem(name.to_string()))?;
        if item.quantity < quantity {
            return Err(InventoryError::OutOfStock {
                item: name.to_string(),
                requested: quantity,
                available: item.quantity,
            });
        }
        item.quantity -= quantity;
        self.log.push(format!("removed {} x{}", name, quantity));
        Ok(item.price * quantity as f64)
    }

    fn total_value(&self) -> f64 {
        self.items.values().map(|i| i.price * i.quantity as f64).sum()
    }

    fn sorted(&self) -> Vec<&Item> {
        let mut v: Vec<&Item> = self.items.values().collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut inv = Inventory::new();
    inv.add("widget", 10, 2.5)?;
    inv.add("gadget", 5, 10.0)?;
    let cost = inv.remove("widget", 3)?;
    println!("cost: {:.2}", cost);
    println!("total: {:.2}", inv.total_value());
    for item in inv.sorted() {
        println!("{:<10} {:>4} {:>8.2}", item.name, item.quantity, item.price);
    }
    match inv.remove("gizmo", 1) {
        Ok(_) => println!("??"),
        Err(e) => println!("error: {}", e),
    }
    if let Err(e) = inv.remove("gadget", 50) {
        println!("error: {} / {:?}", e, e);
    }
    println!("{}", inv.log.join("; "));
    inv.add("nothing", 0, 1.0)?;
    println!("not reached");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        println!("fatal: {}", e);
    }
}