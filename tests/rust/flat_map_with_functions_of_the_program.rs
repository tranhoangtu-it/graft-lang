struct Line(String);
impl Line {
    fn parse(&self) -> Vec<String> { self.0.split(',').map(|s| s.to_string()).collect() }
    fn checked_words(&self) -> Vec<String> { self.0.split(',').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect() }
}
fn main() {
    let l = vec![Line("a,,b".into()), Line("c".into())];
    println!("{:?}", l.iter().flat_map(|l| l.parse()).collect::<Vec<String>>());
    println!("{:?}", l.iter().flat_map(|l| l.checked_words()).collect::<Vec<String>>());
}
