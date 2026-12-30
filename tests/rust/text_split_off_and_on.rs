fn chunks_of(mut s: &str, k: usize) -> Vec<String> {
    let mut out = Vec::new();
    while s.len() > k {
        let (head, tail) = s.split_at(k);
        out.push(head.to_string());
        s = tail;
    }
    out.push(s.to_string());
    out
}

fn halves(mut s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut head;
    while s.len() > 1 {
        (head, s) = s.split_at(s.len() / 2);
        out.push(head);
    }
    out.push(s);
    out
}

fn main() {
    let text = String::from("abcdefgh");
    println!("{:?} [{}]", chunks_of(&text, 3), text);
    println!("{:?} [{}]", halves(&text), text);
    let mut rest = text.as_str();
    let mut seen = Vec::new();
    while !rest.is_empty() {
        let (a, b) = rest.split_at(1);
        seen.push(a);
        rest = b;
    }
    println!("{:?} [{}] [{}]", seen, rest, text);
}
