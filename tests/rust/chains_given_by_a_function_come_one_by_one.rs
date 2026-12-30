fn say(s: &str, n: i64) -> i64 {
    println!("{s}{n}");
    n
}

fn main() {
    let v = vec![1i64, 2, 3];
    let w = vec![10i64, 20];
    println!("{:?}", v.iter().flat_map(|x| w.iter().map(move |y| say("f", x * y))).take(3).collect::<Vec<_>>());
    println!("{:?}", v.iter().flat_map(|x| { say("o", *x); w.iter().map(move |y| say("f", x * y)) }).find(|y| *y > 20));
    println!("{:?}", v.iter().flat_map(|x| { let k = say("k", x * 2); w.iter().chain(&v).filter(move |y| say("t", **y) % 2 == 0).map(move |y| y * k) }).map(|x| say("last", x)).take(4).collect::<Vec<_>>());
    for y in v.iter().flat_map(|x| w.iter().map(move |y| 40 / (x * y - 40))) {
        println!("got {y}");
        if y == 4 || y < -1 {
            break;
        }
    }
    let names: Vec<String> = vec!["ab".into(), "c".into(), "".into(), "def".into()];
    println!("{:?}", names.iter().flat_map(|s| s.chars().map(|c| { println!("c{c}"); c.to_string() + "!" })).skip(1).take(3).collect::<Vec<_>>());
    println!("{:?}", names.iter().flat_map(|s| { let all: Vec<String> = s.chars().map(|c| c.to_string()).collect(); all.into_iter().map(|c| { println!("d{c}"); c }) }).nth(3));
    println!("{:?}", names.iter().map(|s| s.clone() + "x").flat_map(|s| (0..s.len()).map(move |i| { println!("i{i}"); s[i..].to_string() })).take(5).last());
    println!("{:?}", (1..4i64).flat_map(|a| (a..4).map(move |b| (say("a", a), say("b", b)))).find(|(a, b)| a + b == 4));
    println!("{}", (1..4i64).flat_map(|a| (a..4).flat_map(move |b| (b..5).map(move |c| say("c", a * b * c)))).take_while(|x| *x < 9).count());
    println!("{:?}", v.iter().flat_map(|x| w.iter().map(move |y| say("f", x * y)).rev()).skip(1).next());
    let mut out = Vec::new();
    for (i, y) in v.iter().flat_map(|x| w.iter().map(move |y| say("e", x + y))).enumerate() {
        if i == 3 { break; }
        out.push(y);
    }
    println!("{out:?}");
    let mut n = 0;
    println!("{:?}", v.iter().flat_map(|x| { n += 1; w.iter().map(move |y| 100 / (30 - x * y)) }).take(3).collect::<Vec<_>>());
    println!("{n}");
}
