struct T(String);
impl T { fn pad(&self, n: usize) -> String { format!("{}{}", " ".repeat(n), self.0) } }
fn main() { println!("{}|", T("ab".into()).pad(3)); }
