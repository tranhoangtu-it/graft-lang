use std::collections::HashMap;
use std::fmt::{self, Display};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category { Tools = 1, Toys = 2, Food = 4 }

impl Category {
    pub const ALL: [Category; 3] = [Category::Tools, Category::Toys, Category::Food];
    fn as_str(&self) -> &'static str {
        match self { Self::Tools => "tools", Self::Toys => "toys", Self::Food => "food" }
    }
}
impl Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.as_str()) }
}
impl std::str::FromStr for Category {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "tools" => Ok(Category::Tools),
            "toys" => Ok(Category::Toys),
            "food" => Ok(Category::Food),
            _ => Err(format!("unknown category '{}'", s)),
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Item { pub sku: u32, pub name: String, pub qty: u32, pub price_cents: u64, pub category: Category }

#[derive(Debug, Default)]
pub struct Inventory { items: HashMap<u32, Item>, log: Vec<String> }

#[derive(Debug, PartialEq)]
pub enum InvError { Duplicate(u32), Missing(u32), NotEnough { sku: u32, have: u32, want: u32 } }

impl Inventory {
    pub fn new() -> Self { Self::default() }
    pub fn add(&mut self, item: Item) -> Result<&mut Self, InvError> {
        if self.items.contains_key(&item.sku) { return Err(InvError::Duplicate(item.sku)); }
        self.log.push(format!("+{}", item.name));
        self.items.insert(item.sku, item);
        Ok(self)
    }
    pub fn remove(&mut self, sku: u32, qty: u32) -> Result<u64, InvError> {
        let item = self.items.get_mut(&sku).ok_or(InvError::Missing(sku))?;
        if item.qty < qty { return Err(InvError::NotEnough { sku, have: item.qty, want: qty }); }
        item.qty -= qty;
        let total = item.price_cents * u64::from(qty);
        if item.qty == 0 { self.items.remove(&sku); }
        Ok(total)
    }
    pub fn total(&self) -> u64 { self.items.values().map(|i| i.price_cents * i.qty as u64).sum() }
    pub fn by_category(&self) -> HashMap<Category, Vec<&Item>> {
        let mut m: HashMap<Category, Vec<&Item>> = HashMap::new();
        for item in self.items.values() { m.entry(item.category).or_insert_with(Vec::new).push(item); }
        for v in m.values_mut() { v.sort_by_key(|i| i.sku); }
        m
    }
}
fn dollars(cents: u64) -> String { format!("${}.{:02}", cents / 100, cents % 100) }
fn main() {
    let mut inv = Inventory::new();
    inv.add(Item { sku: 1, name: "hammer".into(), qty: 10, price_cents: 1999, category: Category::Tools }).unwrap()
        .add(Item { sku: 2, name: "robot".into(), qty: 3, price_cents: 4950, category: "Toys".parse().unwrap() }).unwrap();
    println!("{:?}", inv.add(Item { sku: 1, name: "x".into(), qty: 1, price_cents: 1, category: Category::Food }).err());
    println!("{:?} {:?}", inv.remove(1, 4).map(dollars), inv.remove(1, 40));
    println!("{:?}", inv.remove(9, 1).unwrap_err());
    println!("{}", dollars(inv.total()));
    let by = inv.by_category();
    for c in Category::ALL.iter() {
        let names: Vec<&str> = by.get(c).map(|v| v.iter().map(|i| i.name.as_str()).collect()).unwrap_or_default();
        println!("{} ({}): {:?}", c, *c as u8, names);
    }
    println!("{:?} {}", "cars".parse::<Category>(), Category::Food as i32 | Category::Tools as i32);
    println!("{}", inv.log.join(" "));
}
