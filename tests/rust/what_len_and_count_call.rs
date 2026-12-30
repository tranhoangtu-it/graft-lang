fn say(s: &str, n: i64) -> i64 { println!("{s}{n}"); n }
fn main() { let v = vec![1i64, 2, 3];
    println!("{}", v.iter().map(|x| say("m", *x)).len());
    println!("{}", v.iter().map(|x| say("m", *x)).count());
    println!("{}", v.iter().map(|x| say("m", *x)).collect::<Vec<_>>().len());
    println!("{}", v.iter().map(|x| say("m", *x)).enumerate().rev().len());
    println!("{}", v.iter().filter(|x| say("m", **x) > 1).map(|x| say("n", *x)).count());
    println!("{}", v.iter().map(|x| 1 / (x - 1)).len());
}
