fn main() {
    let text = String::from("  hi  ");
    let clean = |mut s: &str| -> usize {
        s = s.trim();
        s = &s[1..];
        s.len()
    };
    println!("{} [{}]", clean(&text), text);
    let nums = vec![1, 2, 3];
    let tail = |mut v: &[i32]| {
        v = &v[1..];
        v.iter().sum::<i32>()
    };
    println!("{} {:?}", tail(&nums), nums);
    let words = vec!["aa".to_string(), "bbb".to_string()];
    let lens: Vec<usize> = words.iter().map(|mut w| { if w.len() > 2 { w = &words[0]; } w.len() }).collect();
    println!("{:?} {:?}", lens, words);
}
