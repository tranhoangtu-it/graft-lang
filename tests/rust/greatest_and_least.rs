fn main() {
    let v = vec![3, 1, 2];
    println!("{:?}", v.iter().max());
    println!("{:?}", v.iter().min());
    println!("{:?}", v.iter().max_by_key(|x| **x));
    println!("{:?}", v.iter().min_by_key(|x| **x));
    println!("{:?}", v.iter().max_by(|a, b| a.cmp(b)));
    let m = v.iter().max();
    println!("{:?}", m);
    let e: Vec<i32> = vec![];
    println!("{:?}", e.iter().max());
    println!("{:?}", v.iter().copied().max().map(|x| x + 1));
    println!("{:?}", v.iter().copied().reduce(|a, b| a + b));
    let n = v.iter().max();
    if let Some(x) = n {
        println!("{x}");
    }
    let k = (0..4).map(|i| i * 3 % 5).max();
    println!("{:?}", k);
    let o: Option<&i32> = v.iter().min();
    println!("{o:?}");
    let q = v.iter().max();
    println!("{}", q.unwrap());
    let z = e.iter().max();
    println!("{}", z.is_none());
    match z {
        Some(z) => println!("{z}"),
        None => println!("none"),
    }
    let w = v.iter().min_by_key(|x| (**x - 2).abs());
    if w == Some(&2) {
        println!("two");
    }
    println!("{:?} {:?}", v.iter().max().unwrap(), v.iter().min().copied());
    let sure = v.iter().max().unwrap();
    println!("{:?}", sure);
}
