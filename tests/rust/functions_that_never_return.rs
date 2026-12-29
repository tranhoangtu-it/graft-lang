use std::process;
fn fail(why: &str) -> ! {
    println!("failed: {why}");
    process::exit(3)
}
fn boom(n: i32) -> ! {
    panic!("boom {n}");
}
fn forever(mut n: i32) -> ! {
    loop {
        n += 1;
        if n > 5 {
            fail("loop")
        }
    }
}
fn parse(s: &str) -> i32 {
    match s.parse::<i32>() {
        Ok(n) => n,
        Err(_) => fail("not a number"),
    }
}
fn pick(x: Option<String>) -> String {
    let Some(s) = x else { fail("none") };
    s
}
fn get(x: Option<i32>) -> i32 {
    x.unwrap_or_else(|| fail("no value"))
}
fn least(v: &[i32]) -> i32 {
    if let Some(x) = v.iter().min() {
        return *x;
    }
    fail("nothing there");
}

fn main() {
    println!("{}", parse("4"));
    println!("{}", pick(Some("a".to_string())));
    println!("{}", get(Some(2)));
    let v: i32 = if parse("1") == 1 { 7 } else { boom(1) };
    println!("{v}");
    if v == 8 {
        boom(2);
    }
    if v == 9 {
        forever(v);
    }
    println!("{}", least(&[4, 2, 3]));
}
