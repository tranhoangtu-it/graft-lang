use std::collections::BTreeMap;
use std::fmt;
#[derive(Debug, Clone, PartialEq)]
enum Json { Null, Bool(bool), Num(f64), Str(String), Arr(Vec<Json>), Obj(BTreeMap<String, Json>) }
impl From<i32> for Json { fn from(n: i32) -> Self { Json::Num(n as f64) } }
impl From<f64> for Json { fn from(n: f64) -> Self { Json::Num(n) } }
impl From<bool> for Json { fn from(b: bool) -> Self { Json::Bool(b) } }
impl From<&str> for Json { fn from(s: &str) -> Self { Json::Str(s.to_string()) } }
macro_rules! json {
    (null) => { Json::Null };
    ([ $($e:tt),* $(,)? ]) => { Json::Arr(vec![ $( json!($e) ),* ]) };
    ({ $($k:literal : $v:tt),* $(,)? }) => {{
        let mut m = BTreeMap::new();
        $( m.insert($k.to_string(), json!($v)); )*
        Json::Obj(m)
    }};
    ($e:expr) => { Json::from($e) };
}
impl fmt::Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Json::Null => write!(f, "null"),
            Json::Bool(b) => write!(f, "{}", b),
            Json::Num(n) => write!(f, "{}", n),
            Json::Str(s) => write!(f, "\"{}\"", s),
            Json::Arr(a) => { write!(f, "[")?; for (i, x) in a.iter().enumerate() { if i > 0 { write!(f, ",")?; } write!(f, "{}", x)?; } write!(f, "]") }
            Json::Obj(o) => { write!(f, "{{")?; for (i, (k, x)) in o.iter().enumerate() { if i > 0 { write!(f, ",")?; } write!(f, "\"{}\":{}", k, x)?; } write!(f, "}}") }
        }
    }
}
fn main() {
    let n = 3;
    let j = json!({ "a": 1, "b": [true, null, "x", 2.5], "c": { "d": [], "e": n }, "f": (n + 1) });
    println!("{}", j);
    println!("{}", json!([1, [2, [3]]]));
    println!("{:?}", json!(null));
}
