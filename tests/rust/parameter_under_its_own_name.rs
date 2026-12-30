fn f(mut s: &str) -> String {
    let t = s;
    s = &s[1..];
    let s = s.to_uppercase();
    let mut u = s.clone();
    u.push_str(t);
    u
}

fn g<'a>(mut v: &'a Vec<i32>, w: &'a Vec<i32>) -> i32 {
    let first = v;
    v = w;
    first[0] * 10 + v[0]
}

fn h<'a>(mut n: &'a u64, list: &'a [u64]) -> u64 {
    for x in list.iter().rev() {
        if x < n {
            n = x;
        }
    }
    *n
}

fn main() {
    let t = String::from("abc");
    println!("{} {}", f(&t), t);
    let a = vec![1];
    let b = vec![2];
    println!("{} {:?} {:?}", g(&a, &b), a, b);
    let k = 5;
    println!("{} {}", h(&k, &[9, 3, 4]), k);
}
