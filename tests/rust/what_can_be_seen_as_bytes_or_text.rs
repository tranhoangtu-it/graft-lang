fn sum(data: impl AsRef<[u8]>) -> u32 {
    data.as_ref().iter().map(|&b| b as u32).sum()
}
fn hex<T: AsRef<[u8]>>(data: T) -> String {
    let bytes = data.as_ref();
    let mut s = String::new();
    for b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}
fn shout<S: AsRef<str>>(s: S) -> String {
    s.as_ref().to_uppercase()
}
fn longest<S>(all: &[S]) -> usize
where
    S: AsRef<str>,
{
    all.iter().map(|s| s.as_ref().len()).max().unwrap_or(0)
}
fn name(s: impl Into<String>) -> String {
    let s: String = s.into();
    format!("<{s}>")
}
struct HexBytes(Vec<u8>);
impl AsRef<[u8]> for HexBytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}
struct Tag(String);
impl AsRef<str> for Tag {
    fn as_ref(&self) -> &str {
        &self.0
    }
}
fn main() {
    println!("{} {} {}", sum("abc"), sum(vec![1u8, 2, 3]), sum(b"xyz"));
    println!("{} {}", sum(&[9u8, 8][..]), sum(String::from("q")));
    println!("{} {}", hex("hi"), hex([1u8, 255]));
    println!("{} {}", shout("ab"), shout(String::from("cd")));
    println!(
        "{} {}",
        longest(&["a", "bcd"]),
        longest(&vec![String::from("xy")])
    );
    println!("{} {}", name("n"), name(String::from("m")));
    println!("{} {}", sum(HexBytes(vec![4, 5])), hex(&HexBytes(vec![6])));
    println!(
        "{} {}",
        shout(Tag("t".into())),
        Tag("uv".into()).as_ref().len()
    );
}
