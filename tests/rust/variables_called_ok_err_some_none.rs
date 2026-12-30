use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
struct Report { ok: u32, err: String, none: bool, some: Option<i32> }

#[derive(Debug)]
enum Failure { Parse { err: String }, Missing(String) }

fn parse(text: &str) -> Result<i32, String> {
    match text.trim().parse::<i32>() {
        Ok(ok) => Ok(ok),
        Err(err) => Err(format!("{text}: {err}")),
    }
}

fn first_even(list: &[i32]) -> Option<i32> {
    for some in list {
        if some % 2 == 0 { return Some(*some); }
    }
    None
}

fn describe(err: &str, ok: bool) -> String {
    if ok { format!("fine {err}") } else { format!("bad {err}") }
}

fn lookup(map: &HashMap<String, i32>, key: &str) -> Result<i32, Failure> {
    let none = Failure::Missing(key.to_string());
    map.get(key).copied().ok_or(none)
}

fn sum_all(texts: &[&str]) -> Result<i32, String> {
    let mut total = 0;
    for text in texts {
        let ok = parse(text)?;
        total += ok;
    }
    Ok(total)
}

fn main() {
    let results: Vec<Result<i32, String>> = vec![parse("4"), parse("x"), parse(" 12 ")];
    for (i, err) in results.iter().enumerate() {
        println!("{i} {err:?}");
    }
    let errors: Vec<String> = results.iter().filter_map(|r| r.clone().err()).collect();
    let oks: Vec<i32> = results.iter().filter_map(|r| r.clone().ok()).collect();
    println!("{:?} {:?}", errors, oks);
    let mapped: Vec<String> = results.iter().map(|r| match r { Ok(ok) => format!("ok {ok}"), Err(err) => format!("err {}", err.len()) }).collect();
    println!("{:?}", mapped);
    let lengths: Vec<usize> = errors.iter().map(|err| err.len()).collect();
    println!("{:?}", lengths);
    if let Some(some) = first_even(&[3, 5, 8, 10]) { println!("even {some}"); }
    let none = first_even(&[1, 3]);
    println!("{:?} {}", none, none.is_none());
    let (ok, err) = (oks.len(), errors.len());
    println!("{ok} {err}");
    let report = Report { ok: ok as u32, err: describe("x", err == 0), none: none.is_none(), some: Some(3) };
    println!("{:?}", report);
    let Report { ok, err, none, some } = report.clone();
    println!("{} {} {} {:?}", ok, err, none, some);
    let other = Report { ok, err, none, some };
    println!("{}", other == report);
    let mut map = HashMap::new();
    map.insert("a".to_string(), 1);
    match lookup(&map, "a") { Ok(ok) => println!("found {ok}"), Err(err) => println!("{err:?}") }
    match lookup(&map, "b") { Ok(ok) => println!("found {ok}"), Err(err) => println!("{err:?}") }
    let failure = Failure::Parse { err: "broken".to_string() };
    if let Failure::Parse { err } = &failure { println!("parse {err}"); }
    println!("{:?}", failure);
    println!("{:?} {:?}", sum_all(&["1", "2"]), sum_all(&["1", "z"]));
    let nested: Option<Option<i32>> = Some(None);
    match nested { Some(none) => println!("inner {:?}", none), None => println!("outer") }
    let err = parse("q").map_err(|err| err.to_uppercase());
    println!("{:?}", err);
    let some = Some(5).map(|some| some + 1);
    println!("{:?} {:?}", some, some.or(None));
    let fallback: Result<i32, String> = match parse("zz") { Ok(v) => Ok(v), other => other };
    println!("{:?}", fallback);
}
