// `unzip` into collections inside of a tuple.
use std::collections::HashSet;
fn main() {
    let ((a, b), c): ((Vec<_>, Vec<_>), Vec<_>) = (0..4).map(|i| ((i, i + 1), i + 2)).unzip();
    println!("{:?} {:?} {:?}", a, b, c);
    let (d, (e, f)): (Vec<i32>, (String, HashSet<i32>)) = [(1, ('a', 7)), (2, ('b', 7))].into_iter().unzip();
    println!("{:?} {} {:?}", d, e, f);
    let (g, h): (Vec<i32>, Vec<i32>) = (0..6).partition(|x| x % 2 == 0);
    println!("{:?} {:?}", g, h);
}
