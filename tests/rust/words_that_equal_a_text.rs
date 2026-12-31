#[derive(Debug, Clone, PartialEq)]
struct Tok {
    text: String,
    at: usize,
}
impl PartialEq<str> for Tok {
    fn eq(&self, o: &str) -> bool {
        self.text.eq_ignore_ascii_case(o)
    }
}
impl PartialEq<&str> for Tok {
    fn eq(&self, o: &&str) -> bool {
        self.text.eq_ignore_ascii_case(o)
    }
}
fn main() {
    let ts: Vec<Tok> = "Let x be"
        .split(' ')
        .enumerate()
        .map(|(at, t)| Tok { text: t.into(), at })
        .collect();
    println!("{}", ts[0] == "let");
    println!("{:?}", ts.iter().position(|t| *t == "BE"));
    println!("{}", ts.iter().filter(|t| **t != "x").count());
    println!("{}", ts[0] == ts[0].clone() && ts[0] != ts[1]);
    let i = 1;
    if ts[i] == "X" && i < ts.len() {
        println!("yes {}", ts[i].at);
    }
    while ts[0] == "none" {}
    println!(
        "{}",
        ts.contains(&Tok {
            text: "x".into(),
            at: 1
        })
    );
}
