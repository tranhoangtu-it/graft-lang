use std::collections::BTreeMap;
use std::fmt::Display;
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Size { Small, Medium, Large }
#[derive(Debug, Clone, PartialEq)]
struct Car { plate: String, size: Size }
#[derive(Debug)]
struct Spot { id: u32, size: Size, car: Option<Car> }
#[derive(Debug, PartialEq)]
enum LotError { Full, NotFound(String), AlreadyParked { plate: String, spot: u32 } }
impl Display for LotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self { Self::Full => f.write_str("lot is full"), Self::NotFound(p) => write!(f, "{p} not found"), Self::AlreadyParked { plate, spot } => write!(f, "{plate} is already in {spot}") }
    }
}
struct Lot { spots: Vec<Spot>, tickets: BTreeMap<String, (u32, u64)>, clock: u64, earned: u64 }
impl Lot {
    fn with_spots(counts: &[(Size, u32)]) -> Self {
        let mut id = 0;
        let spots = counts.iter().flat_map(|&(size, n)| (0..n).map(move |_| size)).map(|size| { id += 1; Spot { id, size, car: None } }).collect();
        Lot { spots, tickets: BTreeMap::new(), clock: 0, earned: 0 }
    }
    fn park(&mut self, car: Car) -> Result<u32, LotError> {
        self.clock += 1;
        if let Some((spot, _)) = self.tickets.get(&car.plate) { return Err(LotError::AlreadyParked { plate: car.plate, spot: *spot }); }
        let spot = self.spots.iter_mut().filter(|s| s.car.is_none() && s.size >= car.size).min_by_key(|s| (s.size, s.id)).ok_or(LotError::Full)?;
        self.tickets.insert(car.plate.clone(), (spot.id, self.clock));
        let id = spot.id;
        spot.car = Some(car);
        Ok(id)
    }
    fn leave(&mut self, plate: &str) -> Result<u64, LotError> {
        self.clock += 10;
        let (id, since) = self.tickets.remove(plate).ok_or_else(|| LotError::NotFound(plate.to_owned()))?;
        let spot = self.spots.iter_mut().find(|s| s.id == id).expect("spot exists");
        spot.car.take();
        let fee = match self.clock - since { 0..=10 => 2, 11..=30 => 5, t => 5 + (t - 30) / 10 };
        self.earned += fee;
        Ok(fee)
    }
    fn free(&self) -> usize { self.spots.iter().filter(|s| s.car.is_none()).count() }
}
fn main() {
    let mut lot = Lot::with_spots(&[(Size::Small, 1), (Size::Medium, 1), (Size::Large, 1)]);
    let car = |p: &str, size| Car { plate: p.to_string(), size };
    for c in [car("A", Size::Small), car("B", Size::Small), car("C", Size::Large), car("D", Size::Small), car("A", Size::Small)] {
        match lot.park(c.clone()) { Ok(id) => println!("{} -> {}", c.plate, id), Err(e) => println!("{}: {}", c.plate, e) }
    }
    println!("{:?} {:?} {}", lot.leave("B"), lot.leave("Z").map_err(|e| e.to_string()), lot.free());
    println!("{:?} {:?}", lot.park(car("D", Size::Medium)), lot.leave("A"));
    println!("{} {:?}", lot.earned, lot.tickets);
}
