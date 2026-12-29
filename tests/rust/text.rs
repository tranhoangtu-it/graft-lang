// Texts and characters the way Rust programs usually handle them.
use std::collections::HashMap;

fn is_palindrome(s: &str) -> bool {
    let cs: Vec<char> = s.chars().filter(|c| c.is_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect();
    let n = cs.len();
    for i in 0..n / 2 {
        if cs[i] != cs[n - 1 - i] {
            return false;
        }
    }
    true
}

fn caesar(text: &str, shift: u8) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_lowercase() {
                (((c as u8 - b'a' + shift) % 26) + b'a') as char
            } else if c.is_ascii_uppercase() {
                (((c as u8 - b'A' + shift) % 26) + b'A') as char
            } else {
                c
            }
        })
        .collect()
}

fn run_lengths(s: &str) -> String {
    let mut out = String::new();
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let mut j = i;
        while j < cs.len() && cs[j] == cs[i] {
            j += 1;
        }
        out.push_str(&(j - i).to_string());
        out.push(cs[i]);
        i = j;
    }
    out
}

fn value(c: char) -> usize {
    match c {
        '0'..='9' => c as usize - '0' as usize,
        'a'..='z' => c as usize - 'a' as usize + 10,
        _ => 99,
    }
}

fn main() {
    println!("{} {}", is_palindrome("A man, a plan, a canal: Panama"), is_palindrome("abca"));
    println!("{}", caesar("Hello, World!", 3));
    println!("{}", run_lengths("aaabccdddd"));
    println!("{} {} {}", value('7'), value('c'), value('?'));

    let mut counts: HashMap<char, usize> = HashMap::new();
    for c in "mississippi".chars() {
        *counts.entry(c).or_insert(0) += 1;
    }
    let mut pairs: Vec<(char, usize)> = counts.into_iter().collect();
    pairs.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (c, n) in &pairs {
        println!("{c}: {n}");
    }

    let line = "  key = some value  ";
    if let Some((k, v)) = line.split_once('=') {
        println!("[{}] [{}]", k.trim(), v.trim());
    }
    let parts: Vec<&str> = "a,b,,c".split(',').collect();
    println!("{:?} {}", parts, parts.join("|"));
    let nums: Vec<i64> = "4 8 15 16 23 42".split_whitespace().map(|x| x.parse().unwrap()).collect();
    println!("{:?} {}", nums, nums.iter().sum::<i64>());
    let s = String::from("hello");
    println!("{} {} {}", &s[1..3], s.to_uppercase(), s.len());
    println!("{:?} {:?}", s.find('l'), s.find("xyz"));
    println!("{:?} {:?}", s.chars().nth(1), s.chars().rev().collect::<String>());
    for (i, c) in s.chars().enumerate() {
        if i % 2 == 0 {
            print!("{}", c.to_ascii_uppercase());
        } else {
            print!("{c}");
        }
    }
    println!();
    let words = vec!["apple", "fig", "banana"];
    let longest = words.iter().max_by_key(|w| w.len()).unwrap();
    let mut sorted = words.clone();
    sorted.sort_by_key(|w| w.len());
    println!("{longest} {:?}", sorted);
    println!("{}", s.starts_with("he") && s.ends_with('o') && s.contains("ell"));
    println!("{}", s.replace('l', "L").replace("he", ""));
    let digits: u32 = "a1b2c3".chars().filter_map(|c| c.to_digit(10)).sum();
    println!("{digits}");
    println!("{:?}", "x=1;y=2".split(';').map(|p| p.split('=').collect::<Vec<_>>()).collect::<Vec<_>>());
    match "12x".parse::<i64>() {
        Ok(n) => println!("{n}"),
        Err(_) => println!("no number"),
    }
    println!("{}", "42".parse::<i64>().unwrap_or(0) + "zz".parse::<i64>().unwrap_or(-1));
    println!("{}", "ab".repeat(3));
    println!("{:?} {:?}", "prefix-rest".strip_prefix("prefix-"), "abc".strip_suffix("x"));
    println!("{:?}", "one\ntwo\nthree".lines().map(|l| l.len()).collect::<Vec<usize>>());
    println!("{}", 'a' < 'b');
    let bytes = s.as_bytes();
    println!("{} {}", bytes[0], (bytes[0] - b'a') as usize);
    let mut stack: Vec<char> = Vec::new();
    let mut ok = true;
    for ch in "{[()]}(".chars() {
        match ch {
            '(' | '[' | '{' => stack.push(ch),
            ')' => ok = ok && stack.pop() == Some('('),
            ']' => ok = ok && stack.pop() == Some('['),
            '}' => ok = ok && stack.pop() == Some('{'),
            _ => {}
        }
    }
    println!("{} {:?}", ok && stack.is_empty(), stack);
}
