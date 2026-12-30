fn show(tag: &str, x: i32) -> i32 {
    print!("{}{} ", tag, x);
    x
}
fn main() {
    let v = vec![5, 3, 8, 1];
    println!("{:?}", v.iter().map(|x| show("m", *x)).last());
    println!("{:?}", v.iter().map(|x| show("m", *x)).max());
    println!("{:?}", v.iter().map(|x| show("m", *x)).nth(1));
    println!("{:?}", v.iter().map(|x| show("m", *x)).next());
    println!("{:?}", v.iter().map(|x| show("m", *x)).enumerate().nth(2));
    println!("{:?}", v.iter().map(|x| show("m", *x)).chain([7, 9]).nth(1));
    println!(
        "{:?}",
        v.iter().filter(|x| show("f", **x) > 3).min_by_key(|x| **x)
    );
    println!("{:?}", v.iter().rposition(|x| show("r", *x) == 3));
    println!("{:?}", v.iter().map(|x| show("m", *x)).skip(1).nth(1));
    println!("{:?}", v.iter().map(|x| show("m", *x)).take(3).nth(5));
    println!("{:?}", (1..=5).map(|x| show("m", x)).nth(2));
    println!("{:?}", (1..=5).rev().map(|x| show("m", x)).nth(2));
    println!(
        "{:?}",
        "abc"
            .chars()
            .map(|c| {
                print!("{c} ");
                c
            })
            .nth(1)
    );
    println!("{:?}", v.iter().map(|x| show("m", *x)).sum::<i32>());
    println!(
        "{:?}",
        v.iter()
            .map(|x| show("m", *x).to_string())
            .collect::<Vec<_>>()
            .join("-")
    );
    println!("{}", v.iter().map(|x| show("m", *x)).min().unwrap());
}
