fn main() {
    let lines = vec!["  a b ".to_string(), "xyy".to_string(), " z".to_string()];
    for mut s in lines.iter().map(|l| l.as_str()) {
        s = s.trim();
        while s.ends_with('y') {
            s = &s[..s.len() - 1];
        }
        println!("[{}]", s);
    }
    println!("{:?}", lines);
    let nums = vec![vec![1, 2, 3], vec![4, 5]];
    for row in &nums {
        let mut r = &row[..];
        while r.len() > 1 {
            r = &r[1..];
        }
        println!("{:?}", r);
    }
    println!("{:?}", nums);
}
