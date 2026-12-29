fn main() {
    let s = "Grüße, Jürgen ❤"; println!("{} {} {:?}", s.len(), s.chars().count(), s.find('J')); println!("{}", &s[0..4]); println!("{:?}", s.char_indices().skip(2).take(2).collect::<Vec<_>>());
    println!("{:?}", "a=1;b=2;;c".split(';').map(|p| p.split_once('=')).collect::<Vec<_>>()); println!("{:?}", "  x y  z ".split(' ').collect::<Vec<_>>()); println!("{:?}", "  x y  z ".split_whitespace().rev().collect::<Vec<&str>>());
    println!("{:?} {:?}", "abc".cmp("abd"), "Z" < "a"); println!("{}", "abc".chars().rev().chain("xyz".chars()).collect::<String>()); println!("{:?}", "Hello World".chars().filter(|c| "aeiou".contains(*c)).collect::<String>());
    let mut t = String::from("hello"); t.insert(0, '>'); t.insert_str(1, "> "); t.push_str("!!"); let last = t.pop(); println!("{} {:?}", t, last); t.truncate(4); println!("{:?}", t); t.clear(); println!("{:?} {}", t, t.is_empty());
    println!("{}", "one two three".split(' ').map(|w| { let mut c = w.chars(); match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() } }).collect::<Vec<_>>().join(" "));
    println!("{:?}", "a,b;c".split(|c: char| c == ',' || c == ';').collect::<Vec<_>>()); println!("{:?}", "aXbXc".rsplitn(2, 'X').collect::<Vec<_>>()); println!("{:?} {:?}", "abc".strip_prefix("a"), "abc".strip_suffix("x")); println!("{:?}", "tEST".to_lowercase().char_indices().map(|(i, c)| if i % 2 == 0 { c.to_ascii_uppercase() } else { c }).collect::<String>());
    println!("{:>6}|{:<6}|{:^6}|{:*^7}|{:->5}", "ab", "cd", "ef", "gh", 1); println!("{:?} {:?}", "tab\t\"q\" \\ \u{1F600} \u{7f} é", '\''); println!("{}", "x".repeat(3) + &"-".repeat(2)); println!("{:?}", "line one\nline two\r\n\nlast".lines().map(str::len).collect::<Vec<_>>());
    println!("{:?}", "3,x,5".split(',').map(|n| n.parse::<i32>()).collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())); println!("{:?}", "3,4".split(',').map(str::parse::<i32>).collect::<Result<Vec<_>, _>>()); println!("{:?}", "abcabc".replace("bc", "-").replacen('a', "A", 1)); println!("{}", "z".eq_ignore_ascii_case("Z")); println!("{:?}", "abc".bytes().map(|b| b ^ 1).collect::<Vec<u8>>()); println!("{:?}", String::from_utf8_lossy(&[72, 105, 255])); println!("{:?}", "a\u{301}b".chars().count()); println!("{:?}", "mississippi".matches("ss").count()); println!("{:?}", "a-b".splitn(5, '-').last()); println!("{:?}", "x=1".trim_start_matches("x=").trim_end_matches(char::is_numeric)); println!("{0}-{0}-{1:?} {name}", 1, "q", name = "n");
}



