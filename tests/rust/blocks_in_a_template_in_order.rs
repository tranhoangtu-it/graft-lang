fn main() {
    let mut n = 0;
    println!("{1} {0}", { n += 1; n }, { n += 10; n });
    println!("{b} {a}", a = { n += 1; n }, b = { n *= 2; n });
    println!("{1} {0}", n + 1, { n += 1; n });
}
