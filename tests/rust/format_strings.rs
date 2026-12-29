fn main() {
    let width = 8;
    let prec = 2;
    let x = 3.14159;
    let name = "Ann";
    println!("{0} {1} {0}", "a", "b");
    println!("{w}-{v}", w = 1, v = "z");
    println!("[{:>width$}] [{:<width$}] [{:^width$}]", name, name, name);
    println!("[{:>w$}] [{:>1$}] [{:.*}]", name, 6, 3, x, w = 5);
    println!("[{x:.prec$}] [{x:>width$.prec$}] [{x:>10.3}] [{name:>width$}]");
    println!(
        "[{:08.3}] [{:+}] [{:+.1}] [{:#x}] [{:#010b}] [{:X}] [{:o}]",
        x, 5, x, 255, 5, 255, 8
    );
    println!("[{:*^9}] [{:->6}]", name, 42);
    println!("{:?} {:?} {:?}", 'c', "q\"uote", 1.0);
    println!("{:5}|{:<5}|{:^5}|{:>5}", 1, 2, 3, 4);
    println!("{:?}", f64::NAN);
    let s = format!("{:>1$}", "k", width);
    println!("[{s}]");
    print!("{}{}", 1, 2);
    println!();
    eprintln!("{0:?}", vec![1]);
    assert!(x > 3.0, "x was {x}");
    let v = Vec::<i32>::new();
    println!("{}", v.len());
    let mut m = vec![1, 2, 3];
    println!("{:?}", m);
    let best = m.iter().max_by(|a, b| a.cmp(b));
    println!("{:?}", best);
    let far = m.iter().copied().min_by_key(|a| (a - 4i32).abs());
    println!("{:?}", far);
    std::process::exit(if m.len() == 3 { 0 } else { 1 });
}
