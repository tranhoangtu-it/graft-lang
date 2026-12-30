fn main() {
    let v = vec![4, 7, 1, 8];
    let double = |x: i32| {
        print!("<{}>", x);
        x * 2
    };
    let big = |x: &i32| {
        print!("[{}]", x);
        *x > 5
    };
    let mut n = 0;
    println!("{:?}", (0..10).map(double).skip(3).position(|x| x == 8));
    println!(
        "{:?}",
        v.iter()
            .filter(|x| big(x))
            .map(|x| double(*x))
            .collect::<Vec<_>>()
    );
    println!("{:?}", (4..9).map(double).find(big));
    println!(
        "{:?}",
        (4..9).map(double).filter(big).take(1).collect::<Vec<_>>()
    );
    println!("{:?}", (4..9).map(double).any(|x| x == 14));
    println!("{:?}", (4..9).map(double).nth(1));
    println!("{:?}", Some(3).map(double));
    println!("{:?}", v.iter().copied().max_by_key(|x| double(*x)));
    let mut count = |x: i32| {
        n += 1;
        x
    };
    println!("{:?}", count(3) + count(4));
    println!("{}", n);
}
