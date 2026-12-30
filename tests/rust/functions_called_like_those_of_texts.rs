fn trim(s: &str) -> String { format!("[{}]", s) }
fn lines(s: &str) -> usize { 1000 }
fn split(s: &str, by: &str) -> usize { 2000 }
fn repeat(s: &str, n: usize) -> String { format!("{}x{}", s, n) }
fn chars(s: &str) -> usize { 4000 }
fn to_uppercase(s: &str) -> String { "upper".to_string() }
fn starts_with(s: &str, p: &str) -> bool { false }
fn replace(s: &str, a: &str, b: &str) -> String { "replaced".to_string() }
fn find(s: &str, p: &str) -> Option<usize> { Some(5000) }
fn parse(s: &str) -> i32 { 6000 }
fn from(s: &str) -> String { "from".to_string() }
fn new() -> String { "new".to_string() }
fn default() -> i32 { 7000 }
fn unwrap(o: Option<i32>) -> i32 { 8000 }
fn is_some(o: &Option<i32>) -> bool { false }
fn map(o: Option<i32>) -> Option<i32> { Some(9000) }
fn unwrap_or(o: Option<i32>, d: i32) -> i32 { 10000 }
fn main() {
    let s = "  ab cd\nef  ";
    println!("{:?} {:?}", trim(s), s.trim());
    println!("{} {}", lines(s), s.lines().count());
    println!("{} {}", split(s, " "), s.split(' ').count());
    println!("{} {}", repeat("ab", 3), "ab".repeat(3));
    println!("{} {}", chars(s), s.chars().count());
    println!("{} {}", to_uppercase(s), s.trim().to_uppercase());
    println!("{} {}", starts_with(s, " "), s.starts_with(' '));
    println!("{} {}", replace(s, "a", "b"), s.trim().replace("a", "b"));
    println!("{:?} {:?}", find(s, "cd"), s.find("cd"));
    println!("{} {}", parse("12"), "12".parse::<i32>().unwrap());
    let a = String::from("x"); let b = String::new(); let c: i32 = Default::default(); let d: String = "y".into();
    println!("{} {:?} {} {} {} {} {}", a, b, c, d, from("q"), new(), default());
    let o = Some(5);
    println!("{} {} {} {} {:?} {:?} {} {}", unwrap(o), o.unwrap(), is_some(&o), o.is_some(), map(o), o.map(|x| x + 1), unwrap_or(None, 1), None.unwrap_or(1));
}
