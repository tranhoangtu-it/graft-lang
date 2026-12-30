macro_rules! vec { ($($x:expr),*) => { [$($x + 1),*].to_vec() }; }
macro_rules! assert_eq { ($a:expr, $b:expr) => { if $a == $b { println!("same") } else { println!("other {} {}", $a, $b) } }; }
macro_rules! print_line { ($($a:tt)*) => { println!($($a)*) }; }
fn main() {
    println!("{:?}", vec![1, 2, 3]);
    assert_eq!(1, 2); assert_eq!(2, 2);
    print_line!("{} {name}", 1, name = "n");
    print_line!();
    print_line!("{:>5}|{:<5}|{:^5}|{:05.1}", 1, "a", 'c', 2.55);
}
