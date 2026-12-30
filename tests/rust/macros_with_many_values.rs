macro_rules! list { ($($x:expr),* $(,)?) => { vec![$($x),*] }; }
macro_rules! sum { ($($x:expr),*) => { 0 $(+ $x)* }; }
macro_rules! enum_from { ($n:ident: $($v:ident = $x:literal),*) => { #[derive(Debug, Clone, Copy)] enum $n { $($v = $x),* } impl TryFrom<i32> for $n { type Error = String; fn try_from(x: i32) -> Result<Self, String> { match x { $($x => Ok($n::$v),)* other => Err(format!("{} is no {}", other, stringify!($n))) } } } }; }
enum_from!(Level: Low = 1, Mid = 5, High = 10);
fn main() {
    let big = list![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30,
        31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50];
    println!("{} {}", big.len(), big.iter().sum::<i32>());
    println!("{}", sum!(1, 2, 3, 4, 5, 6, 7, 8, 9, 10));
    println!("{:?} {:?} {}", Level::try_from(5), Level::try_from(6), Level::High as i32);
}
