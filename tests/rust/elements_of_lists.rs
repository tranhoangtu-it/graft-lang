fn command(parts: &[&str]) -> String {
    match parts {
        [] => "nothing".to_string(),
        ["quit"] | ["exit"] => "bye".to_string(),
        ["add", x, y] => match (x.parse::<i32>(), y.parse::<i32>()) {
            (Ok(a), Ok(b)) => format!("{}", a + b),
            _ => format!("no numbers: {} {}", x, y),
        },
        ["say", words @ ..] => words.join(" "),
        [one] => format!("one: {}", one),
        [first, .., last] => format!("{}..{}", first, last),
    }
}
fn sum(v: &[i32]) -> i32 {
    match v {
        [] => 0,
        [x, rest @ ..] => x + sum(rest),
    }
}
fn is_palindrome(s: &[char]) -> bool {
    match s {
        [first, middle @ .., last] => first == last && is_palindrome(middle),
        _ => true,
    }
}
fn kind(v: &Vec<i32>) -> &'static str {
    match v.as_slice() {
        [0, ..] => "starts with zero",
        [.., 0] => "ends with zero",
        [a, b] if a == b => "pair",
        [_, 5..=9, ..] => "second is large",
        [_] | [_, _] => "short",
        _ => "other",
    }
}
#[derive(Debug, Clone, PartialEq)]
enum Tok { Num(f64), Op(char), Name(String) }
fn fold(t: &[Tok]) -> Option<f64> {
    match t {
        [Tok::Num(n)] => Some(*n),
        [Tok::Num(a), Tok::Op('+'), rest @ ..] => fold(rest).map(|b| a + b),
        [Tok::Num(a), Tok::Op('*'), Tok::Num(b), rest @ ..] => {
            let mut next = vec![Tok::Num(a * b)];
            next.extend_from_slice(rest);
            fold(&next)
        }
        _ => None,
    }
}
fn merge(a: &[i32], b: &[i32]) -> Vec<i32> {
    match (a, b) {
        ([], r) | (r, []) => r.to_vec(),
        ([x, xs @ ..], [y, ..]) if x <= y => { let mut v = vec![*x]; v.extend(merge(xs, b)); v }
        (_, [y, ys @ ..]) => { let mut v = vec![*y]; v.extend(merge(a, ys)); v }
    }
}
fn main() {
    for line in ["", "quit", "add 2 40", "add x 1", "say hello big world", "alone", "a b c d"] {
        let parts: Vec<&str> = line.split_whitespace().collect();
        println!("{:?} -> {}", line, command(&parts));
    }
    println!("{} {}", sum(&[1, 2, 3, 4]), sum(&[]));
    for w in ["racecar", "ab", "a", "", "abca"] {
        println!("{} {}", w, is_palindrome(&w.chars().collect::<Vec<_>>()));
    }
    for v in [vec![0, 1], vec![1, 0], vec![4, 4], vec![1, 7, 3], vec![1], vec![1, 2], vec![1, 2, 3], vec![]] {
        println!("{:?}: {}", v, kind(&v));
    }
    let toks = vec![Tok::Num(2.0), Tok::Op('*'), Tok::Num(3.0), Tok::Op('+'), Tok::Num(1.5)];
    println!("{:?} {:?}", fold(&toks), fold(&[Tok::Name("x".into())]));
    println!("{:?}", merge(&[1, 4, 9], &[2, 3, 10, 11]));
    let v = vec![10, 20, 30, 40];
    if let [a, b, ..] = v[..] { println!("{} {}", a, b); }
    if let [.., y, z] = v.as_slice() { println!("{} {}", y, z); }
    let [first, .., last] = v.as_slice() else { panic!("too short") };
    println!("{} {}", first, last);
    if let [x] = v[..] { println!("{}", x); } else { println!("not one"); }
    let words = vec!["key".to_string(), "value".to_string()];
    if let [k, v] = words.as_slice() { println!("{}={}", k, v); }
    let mut rest = &v[..];
    while let [head, tail @ ..] = rest {
        print!("{} ", head);
        rest = tail;
    }
    println!();
    let mut grid = vec![1, 2, 3];
    if let [a, _, c] = grid.as_mut_slice() { std::mem::swap(a, c); }
    println!("{:?}", grid);
    if let [first, ..] = &mut grid[..] { *first += 100; }
    println!("{:?}", grid);
    println!("{}", matches!(v.as_slice(), [10, ..]));
    let rgb = [255u8, 128, 0];
    let [r, g, b] = rgb;
    println!("#{:02x}{:02x}{:02x}", r, g, b);
    let nested = [[1, 2], [3, 4]];
    match &nested[..] {
        [a, b] if a[0] > b[0] => println!("{:?} longer than {:?}", a, b),
        [[x, _], ..] => println!("{}", x),
        _ => println!("other"),
    }
    match "a=1;b=2".split(';').collect::<Vec<_>>().as_slice() {
        [one, two] => println!("{} and {}", one, two),
        other => println!("{} parts", other.len()),
    }
    let args: Vec<String> = vec!["prog".into(), "run".into(), "fast".into()];
    match args.iter().map(|s| s.as_str()).collect::<Vec<_>>()[..] {
        [_, "run", mode] => println!("run {}", mode),
        [_, cmd, ..] => println!("cmd {}", cmd),
        _ => println!("usage"),
    }
    match &args[1..] {
        [cmd, opts @ ..] => println!("{} {:?}", cmd, opts),
        [] => println!("none"),
    }
}

