fn say(s: &str, n: i64) -> i64 { println!("{s}{n}"); n }
fn main() { let v = vec![1i64, 2, 3, 4, 5];
    let w = vec![10i64, 20];
    println!("{:?}", v.iter().map(|x| say("m", *x)).rev().collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|x| say("m", *x)).rev().take(2).collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|x| say("m", *x)).rev().next());
    println!("{:?}", v.iter().map(|x| say("m", *x)).next_back());
    println!("{:?}", v.iter().map(|x| say("m", *x)).enumerate().rev().take(2).collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|x| say("m", *x)).take(3).rev().collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|x| say("m", *x)).skip(3).rev().collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|x| say("m", *x)).chain(w.iter().map(|x| say("w", *x))).rev().take(3).collect::<Vec<_>>());
    println!("{:?}", v.iter().filter(|x| say("f", **x) % 2 == 1).rev().map(|x| say("m", *x)).collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|x| say("m", *x)).rposition(|x| x == 4));
    println!("{:?}", (0..5i64).map(|x| say("m", x)).rev().find(|x| *x < 4));
    println!("{:?}", (0..11i32).map(|x| x as i64).map(|x| say("m", x)).rev().take(2).collect::<Vec<_>>());
    for x in v.iter().map(|x| say("m", *x)).rev() { println!("{x}");
    } println!("{:?}", v.iter().map(|x| say("m", *x)).rev().rev().take(1).collect::<Vec<_>>());
    println!("{:?}", "abc".chars().rev().map(|c| { println!("{c}");
    c }).take(1).collect::<String>());
    println!("{:?}", "abc".chars().map(|c| { println!("{c}");
    c }).rev().take(1).collect::<String>());
}

