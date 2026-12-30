pub(crate) mod cfg {
    #[derive(Debug, Default, Clone)]
    pub(crate) struct Config {
        pub(super) name: String,
        pub(crate) level: u8,
        pub(in crate::cfg) secret: i32,
    }
    impl Config {
        pub(crate) fn new(name: &str) -> Self {
            Config {
                name: name.to_owned(),
                ..Default::default()
            }
        }
        pub(super) fn secret(&self) -> i32 {
            self.secret + hidden::bump()
        }
        pub(self) fn _none(&self) {}
    }
    mod hidden {
        pub(super) fn bump() -> i32 {
            41
        }
    }
    pub(in crate::cfg) fn _x() {}
}
fn main() {
    let c = cfg::Config::new("n");
    println!("{:?} {} {} {}", c, c.name, c.level, c.secret());
}
