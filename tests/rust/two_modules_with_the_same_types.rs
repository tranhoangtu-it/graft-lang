mod v1 {
    #[derive(Debug, Default, Clone)]
    pub struct Config {
        pub size: u8,
    }
    pub fn load() -> Config {
        Config { size: 1 }
    }
    #[derive(Debug)]
    pub enum Kind {
        A,
        B,
    }
}
mod v2 {
    #[derive(Debug, Default, Clone)]
    pub struct Config {
        pub size: u8,
        pub name: String,
    }
    pub fn load() -> Config {
        Config {
            size: 2,
            name: "two".into(),
        }
    }
    impl From<super::v1::Config> for Config {
        fn from(c: super::v1::Config) -> Config {
            Config {
                size: c.size,
                name: "old".into(),
            }
        }
    }
    #[derive(Debug)]
    pub enum Kind {
        B,
        A,
        C,
    }
}
use v2::Config;
fn show(c: &Config) {
    println!("{:?} {}", c, c.name);
}
fn main() {
    let a = v1::load();
    let b = v2::load();
    println!("{:?}", a);
    show(&b);
    let c: Config = a.into();
    show(&c);
    println!("{:?} {:?}", v1::Kind::B as i32, v2::Kind::B as i32);
    println!("{:?}{:?}{:?}", v1::Kind::A, v2::Kind::A, v2::Kind::C);
    let d = v1::Config::default();
    println!("{}", d.size);
}
