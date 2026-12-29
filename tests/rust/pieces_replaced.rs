fn main() {
    let mut v: Vec<i32> = (0..8).collect();
    let old: Vec<i32> = v.splice(2..4, [9, 9, 9]).collect(); println!("{:?} {:?}", old, v);
    v.splice(6.., vec![1]); println!("{:?}", v);
    v.splice(..2, std::iter::empty()); println!("{:?}", v);
    let tail: Vec<i32> = v.drain(3..).collect(); println!("{:?} {:?}", tail, v);
    let head: Vec<i32> = v.drain(..1).collect(); println!("{:?} {:?}", head, v);
    let mut s = String::from("hello world");
    s.replace_range(0..5, "HI"); println!("{s}"); s.replace_range(3.., "all"); println!("{s}"); s.replace_range(..2, ""); println!("[{s}]");
    let mut words: Vec<String> = "a b c d".split(' ').map(String::from).collect();
    words.splice(1..3, ["x".to_string(), "y".to_string(), "z".to_string()]); println!("{}", words.join(","));
    let mut t = String::from("abcdef"); let part: String = t.drain(1..3).collect(); println!("{part} {t}");
}
