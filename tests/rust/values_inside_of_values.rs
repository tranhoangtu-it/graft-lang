// Compare with rustc: values inside of values.
#![allow(unused)]
#[derive(Debug, Clone, PartialEq)] enum J { Null, Bool(bool), Num(f64), Str(String), List(Vec<J>), Obj(Vec<(String, J)>) }
fn show(j: &J) -> String { match j {
    J::Null => "null".into(), J::Bool(b) => b.to_string(), J::Num(n) => n.to_string(), J::Str(s) => format!("\"{s}\""),
    J::List(v) if v.is_empty() => "[]".into(), J::List(v) => format!("[{}]", v.iter().map(show).collect::<Vec<_>>().join(",")),
    J::Obj(kv) => format!("{{{}}}", kv.iter().map(|(k, v)| format!("\"{k}\":{}", show(v))).collect::<Vec<_>>().join(",")) } }
fn get<'a>(j: &'a J, path: &[&str]) -> Option<&'a J> { match (j, path) { (j, []) => Some(j), (J::Obj(kv), [key, rest @ ..]) => kv.iter().find(|(k, _)| k == key).and_then(|(_, v)| get(v, rest)), (J::List(v), [i, rest @ ..]) => v.get(i.parse::<usize>().ok()?).and_then(|v| get(v, rest)), _ => None } }
fn merge(a: J, b: J) -> J { match (a, b) { (J::List(mut a), J::List(b)) => { a.extend(b); J::List(a) } (J::Num(a), J::Num(b)) => J::Num(a + b), (J::Null, x) | (x, J::Null) => x, (J::Str(a), J::Str(b)) => J::Str(a + &b), (_, b) => b } }
fn main() {
    let j = J::Obj(vec![("a".into(), J::List(vec![J::Num(1.0), J::Null, J::Obj(vec![("k".into(), J::Str("v".into()))])])), ("b".into(), J::Bool(true))]);
    println!("{}", show(&j));
    println!("{:?} {:?} {:?} {:?}", get(&j, &["a", "2", "k"]), get(&j, &["a", "9"]), get(&j, &["b", "x"]), get(&j, &["b"]));
    println!("{}", show(&merge(J::List(vec![J::Num(1.0)]), J::List(vec![J::Null]))));
    println!("{} {} {} {}", show(&merge(J::Num(1.0), J::Num(2.0))), show(&merge(J::Null, J::Bool(false))), show(&merge(J::Str("a".into()), J::Null)), show(&merge(J::Str("a".into()), J::Str("b".into()))));
}
