use std::collections::HashMap;
use std::path::{Path, PathBuf};
fn count_words<T: AsRef<str>>(lines: &[T]) -> HashMap<String, usize> {
    let mut m = HashMap::new();
    for l in lines {
        for w in l.as_ref().split_whitespace() {
            *m.entry(w.to_owned()).or_insert(0) += 1;
        }
    }
    m
}
fn join<I, S>(parts: I, sep: &str) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out = String::new();
    for (i, p) in parts.into_iter().enumerate() {
        if i > 0 {
            out.push_str(sep);
        }
        out.push_str(p.as_ref());
    }
    out
}
fn ext<P: AsRef<Path>>(p: P) -> String {
    p.as_ref()
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default()
}
fn crc<B>(data: B) -> u32
where
    B: AsRef<[u8]>,
{
    data.as_ref()
        .iter()
        .fold(0u32, |a, &b| a.rotate_left(3) ^ u32::from(b))
}
fn owned<T: Into<Vec<u8>>>(t: T) -> usize {
    let v: Vec<u8> = t.into();
    v.len()
}
struct Buf {
    data: Vec<u8>,
    used: usize,
}
impl AsRef<[u8]> for Buf {
    fn as_ref(&self) -> &[u8] {
        &self.data[..self.used]
    }
}
fn main() {
    let m = count_words(&["a b a", "b c"]);
    let mut k: Vec<_> = m.into_iter().collect();
    k.sort();
    println!("{:?}", k);
    println!(
        "{} {}",
        join(vec!["x", "y"], "-"),
        join([String::from("p"), String::from("q")], "+")
    );
    println!(
        "{} {} {}",
        ext("a/b.txt"),
        ext(PathBuf::from("c.rs")),
        ext(Path::new("none"))
    );
    println!(
        "{} {} {}",
        crc("abc"),
        crc([1u8, 2]),
        crc(&Buf {
            data: vec![1, 2, 3],
            used: 2
        })
    );
    println!("{} {}", owned("abcd"), owned(vec![1u8]));
    let b = Buf {
        data: b"xyz".to_vec(),
        used: 3,
    };
    println!("{} {:?}", crc(&b), b.as_ref().first());
}
