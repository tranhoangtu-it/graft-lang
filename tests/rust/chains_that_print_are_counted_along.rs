// What a chain prints comes value by value, also where the values are counted by an open range.
fn main() {
    let v = vec![3, 1, 2];
    for (x, i) in v.iter().map(|x| { println!("at {x}"); x * 2 }).zip(10..) {
        println!("{x} {i}");
    }
    for (x, i) in v.iter().inspect(|x| println!("seen {x}")).zip(1..) {
        println!("{x} {i}");
    }
    for x in v.iter().filter(|x| { println!("asked {x}"); **x > 1 }).zip(1..).map(|(a, b)| a * b) {
        println!("{x}");
    }
    let pairs: Vec<(i32, i32)> = v.iter().map(|x| x + 1).zip(1..).collect();
    println!("{pairs:?}");
}
