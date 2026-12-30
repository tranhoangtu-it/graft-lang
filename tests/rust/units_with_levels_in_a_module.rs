mod units {
    pub const KB: u64 = 1 << 10;
    pub const MB: u64 = KB * KB;
    pub static NAMES: &[&str] = &["B", "KB", "MB", "GB"];

    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    #[repr(u8)]
    pub enum Level {
        Low = 1,
        Mid = 5,
        High = 10,
    }

    impl Level {
        pub const ALL: [Level; 3] = [Level::Low, Level::Mid, Level::High];
        pub fn from_number(n: u8) -> Option<Level> {
            Self::ALL.iter().copied().find(|l| *l as u8 == n)
        }
    }

    impl std::str::FromStr for Level {
        type Err = String;
        fn from_str(s: &str) -> Result<Self, Self::Err> {
            match s {
                "low" => Ok(Level::Low),
                "mid" => Ok(Level::Mid),
                "high" => Ok(Level::High),
                other => Err(format!("no level {other}")),
            }
        }
    }

    pub fn human(bytes: u64) -> String {
        let mut value = bytes as f64;
        let mut unit = 0;
        while value >= 1024.0 && unit + 1 < NAMES.len() {
            value /= 1024.0;
            unit += 1;
        }
        format!("{:.1} {}", value, NAMES[unit])
    }
}

use units::{human, Level, MB};

fn main() {
    println!(
        "{} {} {}",
        human(500),
        human(2 * units::KB),
        human(3 * MB + MB / 2)
    );
    println!("{:?} {:?}", Level::from_number(5), Level::from_number(6));
    println!(
        "{:?} {:?}",
        "high".parse::<Level>(),
        "none".parse::<Level>()
    );
    println!("{} {}", Level::Low < Level::High, Level::Mid as i32 + 1);
}
