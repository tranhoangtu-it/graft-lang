use std::collections::HashMap;
use std::sync::Mutex;
const fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}
const G: u32 = gcd(48, 18);
const NAMES: [&str; 3] = ["a", "b", "c"];
const DAYS: [(&str, u32); 2] = [("jan", 31), ("feb", 28)];
static COUNT: Mutex<u32> = Mutex::new(0);
struct Config {
    name: &'static str,
    limits: [u32; 2],
    ratio: f64,
}
impl Config {
    const DEFAULT: Config = Config {
        name: "std",
        limits: [G, 2 * G],
        ratio: 0.5,
    };
    const FAST: Self = Self {
        name: "fast",
        ..Self::DEFAULT
    };
    const fn with(name: &'static str, n: u32) -> Self {
        Config {
            name,
            limits: [n, n],
            ratio: 1.0,
        }
    }
}
const CONFIGS: [Config; 3] = [Config::DEFAULT, Config::with("x", 9), Config::FAST];
struct Matrix {
    cells: [[f64; 2]; 2],
}
impl Matrix {
    pub const IDENTITY: Matrix = Matrix {
        cells: [[1.0, 0.0], [0.0, 1.0]],
    };
    fn trace(&self) -> f64 {
        self.cells[0][0] + self.cells[1][1]
    }
}
fn bump() -> u32 {
    let mut c = COUNT.lock().unwrap();
    *c += 1;
    *c
}
enum Level {
    Low,
    High,
}
impl Level {
    const ALL: [Level; 2] = [Level::Low, Level::High];
    fn name(&self) -> &'static str {
        match self {
            Level::Low => "low",
            Level::High => "high",
        }
    }
}
fn main() {
    println!("{} {}", G, NAMES[1]);
    for (n, d) in DAYS.iter() {
        print!("{n}{d} ");
    }
    println!();
    for c in &CONFIGS {
        println!("{} {:?} {}", c.name, c.limits, c.ratio);
    }
    for c in CONFIGS.iter().filter(|c| c.limits[0] == G) {
        println!("{}", c.name);
    }
    println!(
        "{} {}",
        Matrix::IDENTITY.trace(),
        Matrix::IDENTITY.cells[1][0]
    );
    bump();
    bump();
    println!("{}", bump());
    for l in Level::ALL {
        print!("{} ", l.name());
    }
    println!("{}", Level::ALL.len());
    let mut m: HashMap<&str, u32> = DAYS.into_iter().collect();
    m.insert("mar", 31);
    println!("{}", m.len());
    let mut own = Matrix::IDENTITY;
    own.cells[0][0] = 5.0;
    println!("{} {}", own.trace(), Matrix::IDENTITY.trace());
    let mut names = NAMES;
    names[0] = "z";
    println!("{:?} {:?}", names, NAMES);
}
