fn main() {
    let mut n = 5;
    let mut fs: Vec<Box<dyn FnMut() -> i32>> = Vec::new();
    fs.push(Box::new(move || { n += 1; n }));
    fs.push(Box::new(move || { n += 10; n }));
    for f in fs.iter_mut() { print!("{} ", f()); }
    for f in fs.iter_mut() { print!("{} ", f()); }
    println!("{}", n);
}
