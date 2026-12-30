fn max_by_key<'a, T, F: Fn(&T) -> i32>(mut best: &'a T, others: &'a [T], key: F) -> &'a T {
    for o in others {
        if key(o) > key(best) {
            best = o;
        }
    }
    best
}

fn skip_while<F: Fn(char) -> bool>(mut s: &str, f: F) -> &str {
    while let Some(c) = s.chars().next() {
        if !f(c) {
            break;
        }
        s = &s[c.len_utf8()..];
    }
    s
}

fn main() {
    let first = String::from("kiwi");
    let others = vec![String::from("fig"), String::from("cherry"), String::from("plum")];
    let best = max_by_key(&first, &others, |s| s.len() as i32);
    println!("{} {} {:?}", best, first, others);
    let n = 3;
    let nums = vec![9, 4, 12];
    println!("{} {} {:?}", max_by_key(&n, &nums, |x| *x), n, nums);
    let text = String::from("123abc");
    println!("[{}] [{}]", skip_while(&text, |c| c.is_ascii_digit()), text);
    let uni = String::from("ééx");
    println!("[{}] [{}]", skip_while(&uni, |c| c == 'é'), uni);
}
