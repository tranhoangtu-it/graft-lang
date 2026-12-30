fn say(s: &str, n: i64) -> i64 { println!("{s}{n}"); n }
fn main() { let v = vec![1i64, 2, 3];
    println!("{:?}", v.iter().map(|x| say("m", *x)).skip(say("skip", 1) as usize).collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|x| say("m", *x)).fold(say("init", 1), |a, b| a + b));
    println!("{:?}", v.iter().map(|x| 6 / x).take(say("take", 2) as usize).collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|x| say("m", *x)).chain(vec![say("other", 7)]).collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|x| say("m", *x)).nth(say("n", 1) as usize));
    let mut out = vec![0i64];
    out.extend(v.iter().map(|x| say("m", *x)));
    println!("{out:?}");
}
