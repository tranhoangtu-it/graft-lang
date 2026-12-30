// What a length is when it would leave its range: nothing is counted below zero.
fn middle(v: &[i32]) -> usize {
    v.len() / 2
}

fn main() {
    let v = vec![10, 20, 30];
    let s = "abc";
    println!("{:?} {:?}", v.len().checked_sub(4), v.len().checked_sub(3));
    println!("{} {}", v.len().saturating_sub(4), s.len().saturating_sub(1));
    println!("{} {:?}", v.len().wrapping_sub(4), v.len().overflowing_sub(4));
    println!("{:?} {:?}", s.len().checked_sub(5), s.len().checked_add(5));
    println!("{:?} {:?}", v.len().checked_add_signed(-4), v.len().checked_add_signed(-3));
    println!("{} {}", v.len().saturating_add_signed(-4), v.len().wrapping_add_signed(-4));
    println!("{} {}", v.len().abs_diff(5), v.len().pow(2));
    println!("{:?} {:?}", v.len().checked_mul(usize::MAX), v.len().checked_div(0));
    println!("{} {}", v.len().saturating_mul(usize::MAX) == usize::MAX, v.len().wrapping_mul(3));
    println!("{:?}", (v.len() - 1).checked_sub(3));
    println!("{:?}", (v.len() / 2).checked_sub(2));
    println!("{:?}", middle(&v).checked_sub(2));
    // Beside a number of a kind a length is of that kind.
    let n: usize = 2;
    let k: u32 = 7;
    println!("{:?} {:?}", (v.len() - n).checked_sub(2), (v.len() + n).checked_sub(2));
    println!("{}", (v.len() as u32).wrapping_sub(k));
    println!("{}", v.len() as i64 - 5);
    println!("{}", (v.len() as i32 - 5).abs());
    println!("{}", v.len() as f64 / 2.0);
    match v.len() {
        0 => println!("none"),
        1..=2 => println!("few"),
        n => println!("{} of them", n),
    }
    // The numbers of other kinds keep what they had.
    println!("{} {}", 5i64.saturating_sub(7), (-5i64).saturating_sub(i64::MAX));
    println!("{} {:?}", 5u64.saturating_sub(7), 5u64.checked_sub(7));
    println!("{} {:?}", 5i32.saturating_sub(7), 5u8.checked_sub(7));
}
