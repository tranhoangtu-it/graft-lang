fn next_token(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_start();
    if s.is_empty() {
        return None;
    }
    let end = s.find(char::is_whitespace).unwrap_or(s.len());
    Some((&s[..end], &s[end..]))
}

fn tokens(mut input: &str) -> Vec<&str> {
    let mut out = Vec::new();
    while let Some((tok, rest)) = next_token(input) {
        out.push(tok);
        input = rest;
    }
    out
}

fn parse_sum(mut s: &str) -> i32 {
    let mut total = 0;
    loop {
        let end = s.find('+').unwrap_or(s.len());
        total += s[..end].trim().parse::<i32>().unwrap_or(0);
        if end == s.len() {
            break;
        }
        s = &s[end + 1..];
    }
    total
}

fn main() {
    let line = String::from("  let x =  42 ;");
    println!("{:?}", tokens(&line));
    println!("[{}]", line);
    let expr = String::from("1 + 22 +3");
    println!("{} [{}]", parse_sum(&expr), expr);
}
