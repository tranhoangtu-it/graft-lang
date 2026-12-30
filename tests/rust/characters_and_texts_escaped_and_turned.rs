// Characters and texts escaped, cut, put together from others and turned into bytes and back.

fn case_len_utf16() {
    println!(
        "{} {} {}",
        'a'.len_utf16(),
        '\u{1F600}'.len_utf16(),
        "a\u{1F600}".chars().map(|c| c.len_utf16()).sum::<usize>()
    );
    println!("{}", "a\u{1F600}".encode_utf16().count());
}

fn case_escapes_char() {
    println!(
        "{} {} {}",
        'a'.escape_default(),
        '\n'.escape_default(),
        'é'.escape_default()
    );
    println!("{} {}", 'a'.escape_unicode(), 'é'.escape_unicode());
    println!(
        "{} {} {}",
        '\n'.escape_debug(),
        'é'.escape_debug(),
        '"'.escape_debug()
    );
}

fn case_escapes_str() {
    println!("{} {}", "a\n\"é".escape_default(), "a\té".escape_default());
    println!("{}", "ab".escape_unicode());
    let s: String = "x\ty".escape_default().collect();
    println!("{}", s);
    println!("{}", "q'\\".escape_default().to_string());
}

fn case_char_max() {
    println!("{:?} {}", char::MAX, char::MAX as u32);
    println!("{:?}", char::REPLACEMENT_CHARACTER);
    println!("{:?} {:?}", char::from_u32(0x41), char::from_digit(7, 10));
    println!("{}", char::from(65u8));
}

fn case_eq_ignore() {
    println!(
        "{} {} {}",
        "AbC".eq_ignore_ascii_case("aBc"),
        'a'.eq_ignore_ascii_case(&'A'),
        "é".eq_ignore_ascii_case("É")
    );
    println!("{}", b'a'.eq_ignore_ascii_case(&b'A'));
}

fn case_string_from_iter() {
    let s = String::from_iter(['a', 'b']);
    println!("{}", s);
    let t = String::from_iter(vec!["ab", "c"]);
    println!("{}", t);
    let u: String = vec!["x".to_string(), "y".to_string()].into_iter().collect();
    println!("{}", u);
}

fn case_replace_range() {
    let mut s = "hello".to_string();
    s.replace_range(1..3, "XYZ");
    println!("{}", s);
    s.replace_range(.., "x");
    println!("{}", s);
    s.replace_range(..0, "ab");
    println!("{}", s);
    s.replace_range(..=0, "Q");
    println!("{}", s);
    s.replace_range(1.., "end");
    println!("{}", s);
}

fn case_insert_str() {
    let mut s = "hello".to_string();
    s.insert_str(0, "a ");
    s.insert(1, '-');
    s.insert_str(s.len(), "!");
    println!("{}", s);
    println!("{} {}", s.remove(0), s);
}

fn case_str_retain() {
    let mut s = "h1e2é3".to_string();
    s.retain(|c| !c.is_ascii_digit());
    println!("{}", s);
    s.retain(|c| c != 'é');
    println!("{} {}", s, s.len());
}

fn case_str_split_at() {
    let (a, b) = "héllo".split_at(3);
    println!("{} {}", a, b);
    let mut s = "hello".to_string();
    let t = s.split_off(2);
    println!("{} {}", s, t);
    println!("{:?}", "héllo".split_at_checked(2));
}

fn case_str_drain() {
    let mut s = "hello".to_string();
    let d: String = s.drain(..2).collect();
    println!("{} {}", d, s);
    s.drain(1..);
    println!("{}", s);
    let e: String = s.drain(..).collect();
    println!("{} [{}]", e, s);
    let mut u = "abc".to_string();
    u.drain(..=0);
    println!("{}", u);
}

fn case_char_indices_rev() {
    for (i, c) in "aéb".char_indices().rev() {
        println!("{} {}", i, c);
    }
    println!("{:?}", "aéb".chars().rev().collect::<String>());
    println!("{:?}", "aéb".char_indices().nth(2));
    println!("{:?}", "aéb".char_indices().last());
}

fn case_trims() {
    println!(
        "[{}] [{}] [{}]",
        "xxabxx".trim_start_matches('x'),
        "xxabxx".trim_matches('x'),
        "xxabxx".trim_end_matches("xx")
    );
    println!(
        "[{}] [{}]",
        "12ab34".trim_matches(char::is_numeric),
        "(a)".trim_matches(|c| c == '(' || c == ')')
    );
    println!("[{}]", "abab1".trim_start_matches("ab"));
    println!(
        "{:?} {:?}",
        "pre-x".strip_prefix("pre-"),
        "x.rs".strip_suffix(".rs")
    );
    println!("[{}]", "[a]".trim_matches(&['[', ']'][..]));
}

fn case_from_utf8() {
    println!(
        "{:?} {}",
        std::str::from_utf8(&[104, 105]),
        String::from_utf8(vec![255]).is_err()
    );
    println!("{:?}", String::from_utf8(vec![97, 98]).unwrap());
    println!("{}", String::from_utf8_lossy(&[97, 255, 98]));
    println!("{}", String::from_utf8_lossy(b"ok"));
}

fn case_into_bytes() {
    let b = "hé".to_string().into_bytes();
    println!("{:?}", b);
    println!("{:?}", "ab".as_bytes());
    println!("{:?}", "ab".bytes().map(|b| b + 1).collect::<Vec<u8>>());
    println!(
        "{:?}",
        "ab".bytes().rev().map(|b| b as char).collect::<String>()
    );
    println!("{}", "a".as_bytes()[0] == b'a');
}

fn case_boxed_str() {
    let b: Box<str> = "abc".to_string().into_boxed_str();
    println!("{} {}", b, b.len());
    let c = b.into_string();
    println!("{}", c);
    let r: Box<str> = Box::from("xy");
    println!("{}", r);
    let q: Box<str> = "z".into();
    println!("{}", q);
}

fn case_str_ranges() {
    let s = "hello";
    println!("{:?} {:?} {:?}", s.get(1..3), s.get(9..), s.chars().nth(1));
    println!("{} {}", &s[..2], &s[3..]);
    println!("{:?} {:?}", s.find('l'), s.rfind("l"));
    println!("{:?}", s.is_char_boundary(2));
}

fn case_splits() {
    println!("{:?}", "a,b,,c".split(',').collect::<Vec<_>>());
    println!("{:?}", "a,b,c".splitn(2, ',').collect::<Vec<_>>());
    println!("{:?}", "a,b,c".rsplitn(2, ',').collect::<Vec<_>>());
    println!("{:?}", "a,b,".split_terminator(',').collect::<Vec<_>>());
    println!("{:?}", "a\nb\n".split_inclusive('\n').collect::<Vec<_>>());
    println!(
        "{:?} {:?}",
        "k=v=w".split_once('='),
        "k=v=w".rsplit_once('=')
    );
    println!("{:?}", "a1b2".split(char::is_numeric).collect::<Vec<_>>());
    println!("{:?}", " a  b ".split(' ').collect::<Vec<_>>());
}

fn case_matches_fns() {
    println!(
        "{:?} {}",
        "abcab".matches("ab").count(),
        "a1b2".matches(char::is_numeric).collect::<String>()
    );
    println!("{:?}", "abcab".match_indices("ab").collect::<Vec<_>>());
    println!(
        "{} {}",
        "aXbX".replace('X', "-"),
        "aXbX".replacen("X", "", 1)
    );
}

fn case_char_fns() {
    println!(
        "{} {} {} {}",
        'a'.is_alphanumeric(),
        '9'.is_ascii_digit(),
        ' '.is_whitespace(),
        'Z'.is_uppercase()
    );
    println!("{:?} {:?}", 'f'.to_digit(16), 'g'.to_digit(16));
    println!("{}", ('a'..='e').collect::<String>());
    println!("{} {}", ('a' as u8 + 2) as char, 'c' as u32 - 'a' as u32);
}

fn case_into_kinds() {
    let k: String = 'q'.into();
    let p: Option<i32> = 5.into();
    let q: Vec<u8> = "ab".into();
    println!("{} {:?} {:?}", k, p, q);
    let r: String = "x".into();
    println!("{}", r);
    let f: f64 = 3.into();
    println!("{}", f);
    let n: i64 = 7i32.into();
    println!("{}", n);
}

fn case_vec_from_str() {
    let a = Vec::from("ab");
    println!("{:?}", a);
    let b = Vec::from([1, 2]);
    println!("{:?}", b);
    let c: Vec<char> = "ab".chars().collect();
    println!("{:?}", c);
    let d = String::from('c');
    println!("{}", d);
    let e: Vec<u8> = "hé".to_string().into();
    println!("{:?}", e);
}

fn case_bool_from() {
    println!("{} {}", i32::from(true), u8::from(false));
    println!("{} {}", u32::from('a'), u64::from(3u8));
    println!("{:?} {:?}", u8::try_from('a'), char::try_from(97u8));
    println!("{:?}", "true".parse::<bool>());
    println!("{:?}", (1, 2) == (1, 2).into());
}

fn case_lines_words() {
    for (i, l) in "a b\nc\r\n\nd".lines().enumerate() {
        println!("{} [{}] {}", i, l, l.split_whitespace().count());
    }
    println!(
        "{}",
        "Hello World"
            .split_whitespace()
            .rev()
            .collect::<Vec<_>>()
            .join(" ")
    );
    println!("{:?}", "a b".split_ascii_whitespace().last());
}

fn case_string_cmp() {
    println!(
        "{:?} {} {}",
        "a".cmp("b"),
        "a" < "B",
        "abc".to_string() > "abb".to_string()
    );
    println!("{} {}", "Zebra".to_lowercase(), "straße".to_uppercase());
    println!("{:?}", ["b", "a"].iter().min());
    println!("{}", "abc".chars().all(char::is_alphabetic));
}

fn case_make_ascii() {
    let mut s = "aBc".to_string();
    s.make_ascii_uppercase();
    println!("{}", s);
    s.make_ascii_lowercase();
    println!("{} {} {}", s, s.to_ascii_uppercase(), s.is_ascii());
    println!(
        "{:?}",
        s.char_indices()
            .map(|(i, c)| if i == 0 { c.to_ascii_uppercase() } else { c })
            .collect::<String>()
    );
}

fn case_string_pop_push() {
    let mut s = String::with_capacity(8);
    s.push('a');
    s.push_str("bc");
    println!("{:?} {:?}", s.pop(), s.len());
    s.truncate(1);
    println!("{}", s);
    s.clear();
    println!("{:?} {}", s.pop(), s.is_empty());
    s += "xy";
    s.extend(['a', 'b']);
    s.extend(vec!["cd", "e"]);
    println!("{}", s);
}

fn case_utf16() {
    let v: Vec<u16> = "aé".encode_utf16().collect();
    println!("{:?}", v);
    println!("{}", String::from_utf16_lossy(&v));
}

fn main() {
    case_len_utf16();
    case_escapes_char();
    case_escapes_str();
    case_char_max();
    case_eq_ignore();
    case_string_from_iter();
    case_replace_range();
    case_insert_str();
    case_str_retain();
    case_str_split_at();
    case_str_drain();
    case_char_indices_rev();
    case_trims();
    case_from_utf8();
    case_into_bytes();
    case_boxed_str();
    case_str_ranges();
    case_splits();
    case_matches_fns();
    case_char_fns();
    case_into_kinds();
    case_vec_from_str();
    case_bool_from();
    case_lines_words();
    case_string_cmp();
    case_make_ascii();
    case_string_pop_push();
    case_utf16();
}
