// Compare with rustc: commands in lines.
#![allow(unused)]
use std::collections::BTreeMap;
#[derive(Debug, PartialEq)]
enum Cmd<'a> { Set(&'a str, i64), Get(&'a str), Del { keys: Vec<&'a str> }, Incr(&'a str, i64), Dump }
#[derive(Debug, PartialEq)]
enum Bad { Empty, Unknown(String), Number(String), Arity { cmd: String, got: usize } }
fn parse(line: &str) -> Result<Cmd<'_>, Bad> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let num = |s: &str| s.parse::<i64>().map_err(|_| Bad::Number(s.to_string()));
    Ok(match words[..] {
        [] => return Err(Bad::Empty),
        ["set" | "SET", k, v] => Cmd::Set(k, num(v)?),
        ["get", k] => Cmd::Get(k),
        ["del", ref keys @ ..] if !keys.is_empty() => Cmd::Del { keys: keys.to_vec() },
        ["incr", k] => Cmd::Incr(k, 1),
        ["incr", k, "by", n] => Cmd::Incr(k, num(n)?),
        ["dump"] => Cmd::Dump,
        [cmd @ ("set" | "get" | "del" | "incr" | "dump"), ref args @ ..] => return Err(Bad::Arity { cmd: cmd.to_string(), got: args.len() }),
        [other, ..] => return Err(Bad::Unknown(other.to_string())),
    })
}
fn main() {
    let mut db: BTreeMap<String, i64> = BTreeMap::new();
    for line in ["set a 5", "SET b x", "get a", "get", "incr a", "incr a by 10", "incr a by z", "del a b", "del", "", "fly high", "dump", "dump now", "get a", "set c 3"] {
        match parse(line) {
            Ok(Cmd::Set(k, v)) => { db.insert(k.to_string(), v); println!("ok"); }
            Ok(Cmd::Get(k)) => match db.get(k) { Some(v @ 0..=9) => println!("small {v}"), Some(v) => println!("{v}"), None => println!("nil") },
            Ok(Cmd::Incr(k, by)) => { let n = db.entry(k.to_string()).or_insert(0); *n += by; println!("{n}"); }
            Ok(Cmd::Del { keys }) => println!("{}", keys.iter().filter(|k| db.remove(**k).is_some()).count()),
            Ok(Cmd::Dump) => println!("{db:?}"),
            Err(Bad::Empty) => println!("-"),
            Err(e @ (Bad::Unknown(_) | Bad::Number(_))) => println!("error: {e:?}"),
            Err(Bad::Arity { cmd, got: n @ (0 | 1) }) => println!("{cmd}: only {n}"),
            Err(Bad::Arity { cmd, got }) => println!("{cmd}: {got}"),
        }
    }
}
