use std::ops::{Bound, RangeBounds};
fn part<R: RangeBounds<usize>>(v: &[i32], r: R) -> i32 {
    let from = match r.start_bound() {
        Bound::Included(&s) => s,
        Bound::Excluded(&s) => s + 1,
        Bound::Unbounded => 0,
    };
    let to = match r.end_bound() {
        Bound::Included(&e) => e + 1,
        Bound::Excluded(&e) => e,
        Bound::Unbounded => v.len(),
    };
    v[from..to].iter().sum()
}
fn has(r: impl RangeBounds<i32>, x: i32) -> bool {
    r.contains(&x)
}
fn main() {
    let v = [1, 2, 3, 4, 5];
    println!(
        "{} {} {} {} {} {}",
        part(&v, 1..3),
        part(&v, 1..=3),
        part(&v, ..2),
        part(&v, 2..),
        part(&v, ..),
        part(&v, ..=2)
    );
    println!("{} {} {}", has(1..3, 3), has(1..=3, 3), has(..0, 5));
    println!("{}", part(&v, (Bound::Excluded(1), Bound::Unbounded)));
}
