fn say(s: &str, n: i64) -> i64 { println!("{s}{n}"); n }
fn main() { let v = vec!["1", "x", "3", "4"];
    println!("{:?}", v.iter().map(|s| { println!("p{s}");
    s.parse::<i64>().ok() }).flatten().take(2).collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|s| { println!("p{s}");
    s.parse::<i64>() }).flatten().map(|x| say("n", x)).next());
    println!("{:?}", v.iter().filter_map(|s| { println!("p{s}");
    s.parse::<i64>().ok() }).rev().next());
    println!("{:?}", v.iter().map(|s| { println!("p{s}");
    s.parse::<i64>() }).collect::<Result<Vec<_>, _>>().is_err());
    println!("{:?}", v.iter().map(|s| { println!("p{s}");
    s.parse::<i64>() }).sum::<Result<i64, _>>().is_err());
    println!("{:?}", v.iter().map(|s| s.parse::<i64>().unwrap()).next());
    let t: Vec<String> = v.iter().map(|s| s.to_string()).collect();
    println!("{:?}", t.iter().map(|s| { println!("{s}");
    s.clone() }).max_by_key(|s| { println!("k{s}");
    s.len() }));
    println!("{:?}", t.iter().map(|s| { println!("{s}");
    s.clone() }).max());
    println!("{:?}", t.iter().map(|s| { println!("{s}");
    s.clone() }).map(|s| { println!("{s}");
    s + "!" }).min());
}
