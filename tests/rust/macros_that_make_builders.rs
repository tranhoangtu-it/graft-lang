macro_rules! builder {
    ($name:ident => $b:ident { $($field:ident : $t:ty = $default:expr),* $(,)? }) => {
        #[derive(Debug, Clone)]
        struct $name { $($field: $t,)* }
        struct $b { $($field: Option<$t>,)* }
        impl $b {
            fn new() -> Self { $b { $($field: None,)* } }
            $(fn $field(mut self, value: $t) -> Self { self.$field = Some(value); self })*
            fn build(self) -> $name { $name { $($field: self.$field.unwrap_or($default),)* } }
        }
    };
}
builder!(Server => ServerBuilder { host: String = "localhost".to_string(), port: u16 = 8080, tags: Vec<String> = Vec::new(), rate: f64 = 0.5 * 2.0 });
fn main() {
    let s = ServerBuilder::new().port(99).tags(vec!["a".into()]).build();
    println!("{:?}", s);
    let d = ServerBuilder::new().build();
    println!("{} {} {}", d.host, d.port, d.rate);
}
