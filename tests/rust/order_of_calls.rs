fn main() {
    let v = vec![3, 1, 2];
    println!("{:?} {:?}", v.iter().max(), v.iter().min());
    println!("{:?}", v.iter().max_by_key(|x| **x));
    let m = v.iter().max(); println!("{:?}", m);
    let e: Vec<i32> = vec![]; println!("{:?}", e.iter().max());
    if v.iter().copied().max() == Some(3) { println!("three"); }
    let w = v.iter().map(|x| { println!("map {x}"); x * 2 }).filter(|x| { println!("filter {x}"); x % 4 == 0 }).collect::<Vec<_>>();
    println!("{:?}", w);
    let mut chars = "hello".chars(); let first: String = chars.by_ref().take(2).collect(); let rest: String = chars.collect(); println!("{first} {rest}");
    let r = ["1", "2", "x", "4"].iter().map(|s| { println!("p {s}"); s.parse::<i32>() }).collect::<Result<Vec<_>, _>>(); println!("{:?}", r.is_err());
    let f = v.iter().map(|x| { println!("see {x}"); x }).any(|x| *x == 3); println!("{f}");
}
