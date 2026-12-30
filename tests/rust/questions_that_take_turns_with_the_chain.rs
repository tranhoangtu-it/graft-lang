fn say(s: &str, n: i64) -> i64 { println!("{s}{n}"); n }
fn main() { let v = vec![1i64, 2, 3, 4];
    println!("{:?}", v.iter().map(|x| say("m", *x)).try_fold(0i64, |a, x| { say("t", x);
    if x == 3 { None } else { Some(a + x) } }));
    println!("{:?}", v.iter().map(|x| say("m", *x)).max_by_key(|x| say("k", *x % 3)));
    println!("{:?}", v.iter().map(|x| say("m", *x)).min_by_key(|x| say("k", *x % 3)).unwrap());
    println!("{:?}", v.iter().map(|x| say("m", *x)).reduce(|a, b| say("r", a + b)));
    println!("{:?}", v.iter().map(|x| say("m", *x)).partition::<Vec<i64>, _>(|x| say("p", *x) > 2));
    println!("{:?}", v.iter().map(|x| say("m", *x)).max_by(|a, b| { say("a", *a);
    say("b", *b);
    a.cmp(b) }));
    println!("{:?}", v.iter().map(|x| say("m", *x)).min_by(|a, b| { say("a", *a);
    say("b", *b);
    a.cmp(b) }));
    println!("{:?}", v.iter().map(|x| say("m", *x)).map(|x| if x == 3 { None } else { Some(x) }).sum::<Option<i64>>());
    println!("{:?}", v.iter().map(|x| say("m", *x)).map(|x| if x == 9 { Err("no") } else { Ok(x) }).product::<Result<i64, &str>>());
    println!("{}", v.iter().map(|x| say("m", *x)).is_sorted());
    println!("{}", [3i64, 1, 2].iter().map(|x| say("m", *x)).is_sorted());
    
    println!("{}", v.iter().map(|x| say("m", *x)).map(|x| say("n", x)).sum::<i64>());
}

