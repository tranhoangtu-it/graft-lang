#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
}
impl From<bool> for Json {
    fn from(b: bool) -> Self {
        Json::Bool(b)
    }
}
impl From<f64> for Json {
    fn from(b: f64) -> Self {
        Json::Num(b)
    }
}
impl From<i32> for Json {
    fn from(b: i32) -> Self {
        Json::Num(b as f64)
    }
}
impl From<&str> for Json {
    fn from(b: &str) -> Self {
        Json::Str(b.to_string())
    }
}
impl From<String> for Json {
    fn from(b: String) -> Self {
        Json::Str(b)
    }
}
impl<T: Into<Json>> From<Vec<T>> for Json {
    fn from(v: Vec<T>) -> Self {
        Json::Arr(v.into_iter().map(Into::into).collect())
    }
}
impl<T: Into<Json>> From<Option<T>> for Json {
    fn from(v: Option<T>) -> Self {
        match v {
            Some(x) => x.into(),
            None => Json::Null,
        }
    }
}
fn main() {
    println!("{:?}", Json::from(true));
    println!("{:?}", Json::from(1.5));
    println!("{:?}", Json::from(3));
    println!("{:?}", Json::from("a"));
    println!("{:?}", Json::from(vec![1, 2]));
    println!("{:?}", Json::from(vec!["x", "y"]));
    println!("{:?}", Json::from(Some(2.5)));
    println!("{:?}", Json::from(None::<bool>));
    let j: Json = String::from("z").into();
    println!("{:?}", j);
}
