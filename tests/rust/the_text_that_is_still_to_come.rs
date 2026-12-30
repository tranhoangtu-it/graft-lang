fn rest_after(text: &str, count: usize) -> String {
    let mut letters = text.chars();
    for _ in 0..count {
        letters.next();
    }
    let rest = letters.as_str();
    let other = format!("{}-{}", count, text.len());
    format!("{}|{}", rest, other)
}

fn main() {
    let mut it = "hello".chars();
    it.next();
    let rest = it.as_str();
    let filler: Vec<String> = (0..20).map(|n| format!("filler {}", n)).collect();
    println!("{} {}", rest, filler.len());
    it.next();
    let mut later = it.as_str();
    println!("{} {}", later, rest);
    it.next_back();
    later = it.as_str();
    let more = format!("{}{}", later, later);
    println!("{} {} {:?}", later, more, it.next());
    println!("{} {}", rest_after("straße", 4), rest_after("ab", 5));
}