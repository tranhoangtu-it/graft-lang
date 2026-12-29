fn main() {
    let mut v: Vec<String> = (0..10).map(|i| format!("s{}", i % 4)).collect();
    v.sort();
    v.dedup();
    println!("{v:?}");
    v.retain(|s| s != "s1");
    println!("{v:?}");
    v.retain(|_| true);
    println!("{}", v.len());
    v.retain(|_| false);
    println!("{}", v.len());
    v.push("x".to_string());
    println!("{v:?}");
    let mut e: Vec<i32> = Vec::new();
    e.retain(|x| *x > 1);
    e.dedup();
    println!("{e:?}");
    let mut n = vec![1, 1, 2, 2, 2, 3, 1, 1];
    n.dedup();
    println!("{n:?}");
    n.retain(|x| x % 2 == 1);
    println!("{n:?}");
    let mut p = vec![
        (1, "a".to_string()),
        (1, "a".to_string()),
        (2, "b".to_string()),
    ];
    p.dedup();
    println!("{p:?}");
    p.retain(|(k, _)| *k == 2);
    println!("{p:?}");
    let mut one = vec![5];
    one.dedup();
    println!("{one:?}");
}
