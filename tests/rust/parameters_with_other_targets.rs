// a reference that is given another target
struct Node {
    val: i32,
    next: Option<Box<Node>>,
}

fn last_val(mut cur: &Node) -> i32 {
    while let Some(n) = &cur.next {
        cur = n;
    }
    cur.val
}

fn skip_spaces(mut s: &str) -> &str {
    while s.starts_with(' ') {
        s = &s[1..];
    }
    s
}


fn bigger_len<'a>(mut a: &'a Vec<i32>, b: &'a Vec<i32>) -> usize {
    if b.len() > a.len() {
        a = b;
    }
    a.len()
}

fn pick_name<'a>(mut best: &'a String, others: &'a [String]) -> &'a String {
    for o in others {
        if o.len() > best.len() {
            best = o;
        }
    }
    best
}

fn count_down(mut n: u32, mut acc: Vec<u32>) -> Vec<u32> {
    while n > 0 {
        acc.push(n);
        n -= 1;
    }
    acc
}

fn trim_both(mut s: String) -> String {
    while s.ends_with('!') {
        s.pop();
    }
    s.insert(0, '<');
    s
}

fn halve<'a>(mut v: &'a mut Vec<i32>, other: &'a mut Vec<i32>) -> usize {
    v.push(1);
    if other.len() > 1 {
        v = other;
    }
    v.push(2);
    v.len()
}

fn main() {
    let list = Node { val: 1, next: Some(Box::new(Node { val: 2, next: Some(Box::new(Node { val: 3, next: None })) })) };
    println!("{} {}", last_val(&list), last_val(&list));
    println!("{} {}", list.val, list.next.is_some());
    let padded = String::from("   text ");
    println!("[{}] [{}]", skip_spaces(&padded), padded);
    let nums = vec![1, 2, 3, 4];
    
    let small = vec![1];
    let large = vec![1, 2, 3];
    println!("{} {:?} {:?}", bigger_len(&small, &large), small, large);
    let first = String::from("ab");
    let others = vec![String::from("abcd"), String::from("abc")];
    println!("{} {} {:?}", pick_name(&first, &others), first, others);
    let start = 3;
    let base = vec![9];
    println!("{:?} {} {:?}", count_down(start, base.clone()), start, base);
    let loud = String::from("hey!!!");
    println!("{} {}", trim_both(loud.clone()), loud);
    let mut v1 = vec![0];
    let mut v2 = vec![0, 0];
    println!("{} {:?} {:?}", halve(&mut v1, &mut v2), v1, v2);

    // locals
    let a = String::from("a");
    let b = String::from("b");
    let mut r = &a;
    let before = r.clone();
    if b > a {
        r = &b;
    }
    println!("{} {} {} {}", a, b, r, before);
    let (mut p, mut q) = (&a, &b);
    std::mem::swap(&mut p, &mut q);
    println!("{} {} {} {}", a, b, p, q);
    let mut x = 1;
    let mut y = 2;
    let mut m = &mut x;
    *m += 10;
    m = &mut y;
    *m += 20;
    println!("{} {}", x, y);
    let words = vec!["pear".to_string(), "fig".to_string(), "banana".to_string()];
    let mut longest = &words[0];
    let mut shortest = &words[0];
    for w in &words {
        if w.len() > longest.len() {
            longest = w;
        }
        if w.len() < shortest.len() {
            shortest = w;
        }
    }
    println!("{} {} {:?}", longest, shortest, words);
    let mut cur = &list;
    let mut depth = 0;
    while let Some(n) = &cur.next {
        cur = n;
        depth += 1;
    }
    println!("{} {} {}", depth, cur.val, list.val);
    let mut slice = &nums[..];
    let mut steps = 0;
    while slice.len() > 1 {
        slice = &slice[slice.len() / 2..];
        steps += 1;
    }
    println!("{} {:?} {:?}", steps, slice, nums);
    let mut text = "a,b;c,d";
    let mut fields = Vec::new();
    while let Some(i) = text.find(|c| c == ',' || c == ';') {
        fields.push(&text[..i]);
        text = &text[i + 1..];
    }
    fields.push(text);
    println!("{:?} {}", fields, text);
}
