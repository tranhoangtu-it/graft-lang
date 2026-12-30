use std::collections::BTreeMap;
use std::fmt::{self, Display};
#[derive(Debug, Clone, PartialEq)]
enum Value { Null, Bool(bool), Num(f64), Str(String), List(Vec<Value>), Map(BTreeMap<String, Value>) }
trait ToValue { fn to_value(&self) -> Value; }
impl ToValue for i32 { fn to_value(&self) -> Value { Value::Num(*self as f64) } }
impl ToValue for f64 { fn to_value(&self) -> Value { Value::Num(*self) } }
impl ToValue for bool { fn to_value(&self) -> Value { Value::Bool(*self) } }
impl ToValue for str { fn to_value(&self) -> Value { Value::Str(self.to_string()) } }
impl ToValue for String { fn to_value(&self) -> Value { Value::Str(self.clone()) } }
impl<T: ToValue> ToValue for Vec<T> { fn to_value(&self) -> Value { Value::List(self.iter().map(|x| x.to_value()).collect()) } }
impl<T: ToValue> ToValue for Option<T> { fn to_value(&self) -> Value { match self { Some(x) => x.to_value(), None => Value::Null } } }
struct User { name: String, age: i32, tags: Vec<String>, boss: Option<Box<User>> }
impl ToValue for User { fn to_value(&self) -> Value { let mut m = BTreeMap::new(); m.insert("name".to_string(), self.name.to_value()); m.insert("age".to_string(), self.age.to_value()); m.insert("tags".to_string(), self.tags.to_value()); m.insert("boss".to_string(), match &self.boss { Some(b) => b.to_value(), None => Value::Null }); Value::Map(m) } }
impl Value {
    fn write(&self, f: &mut fmt::Formatter<'_>, indent: usize) -> fmt::Result {
        let pad = "  ".repeat(indent + 1);
        match self {
            Value::Null => write!(f, "null"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Num(n) => write!(f, "{n}"),
            Value::Str(s) => write!(f, "{s:?}"),
            Value::List(items) if items.is_empty() => write!(f, "[]"),
            Value::List(items) => {
                writeln!(f, "[")?;
                for (i, item) in items.iter().enumerate() { write!(f, "{pad}")?; item.write(f, indent + 1)?; writeln!(f, "{}", if i + 1 < items.len() { "," } else { "" })?; }
                write!(f, "{}]", "  ".repeat(indent))
            }
            Value::Map(m) => {
                writeln!(f, "{{")?;
                let last = m.len();
                for (i, (k, v)) in m.iter().enumerate() { write!(f, "{pad}{k:?}: ")?; v.write(f, indent + 1)?; if i + 1 != last { write!(f, ",")?; } writeln!(f)?; }
                write!(f, "{}}}", "  ".repeat(indent))
            }
        }
    }
    fn depth(&self) -> usize { match self { Value::List(v) => 1 + v.iter().map(Value::depth).max().unwrap_or(0), Value::Map(m) => 1 + m.values().map(|v| v.depth()).max().unwrap_or(0), _ => 0 } }
}
impl Display for Value { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { self.write(f, 0) } }
fn main() {
    let boss = User { name: "Ann".into(), age: 50, tags: vec![], boss: None };
    let u = User { name: "Bob \"B\"".into(), age: 30, tags: vec!["x".into(), "y".into()], boss: Some(Box::new(boss)) };
    let v = u.to_value();
    println!("{}", v); println!("{}", v.depth());
    println!("{}", vec![Some(1), None].to_value()); println!("{}", "hi".to_value()); println!("{}", vec![vec![1.5, 2.0], vec![]].to_value()); println!("{}", true.to_value());
}