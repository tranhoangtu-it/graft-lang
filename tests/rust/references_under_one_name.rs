fn f(mut s: &str, n: i32) -> String {
    if n > 0 {
        s = &s[1..];
        let mut s = String::from(s);
        s = s + "!";
        s.push('?');
        return s;
    }
    {
        let mut s = 5;
        s += n;
        print!("{} ", s);
    }
    s.to_string()
}

fn main() {
    let t = String::from("tree");
    println!("{} {} {}", f(&t, 1), f(&t, 0), t);
    let a = vec![1, 2];
    let b = vec![3];
    let mut cur = &a;
    println!("{}", cur.len());
    cur = &b;
    println!("{}", cur.len());
    let mut cur = a.clone();
    cur = b.clone();
    cur.push(4);
    println!("{:?} {:?} {:?}", cur, a, b);
}
