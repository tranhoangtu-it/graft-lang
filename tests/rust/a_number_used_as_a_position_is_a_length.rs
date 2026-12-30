// A number that starts bare and is used as a position is a length, which stops at zero.
fn take(n: usize) -> usize {
    n
}

fn main() {
    let v = vec![10u32, 20, 30];
    let mut i = 0;
    while i < v.len() {
        println!("{} {:?} {:?}", i.saturating_sub(1), i.checked_sub(1), v.get(i));
        i += 1;
    }
    let mut at = 0;
    println!("{}", take(at).wrapping_sub(1));
    at += 1;
    println!("{:?}", at.checked_sub(2));
    let mut low = 0;
    let mut high = v.len();
    while low < high {
        let middle = low + (high - low) / 2;
        if v[middle] < 25 {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    println!("{low} {:?} {:?}", low.checked_sub(3), high.saturating_sub(9));
    let k = 1;
    println!("{}", v[k]);
    println!("{:?} {} {}", k.checked_sub(2), k.wrapping_sub(3), k.abs_diff(5));
    let skipped = 2;
    let rest: Vec<u32> = v.iter().skip(skipped).cloned().collect();
    println!("{:?} {:?}", rest, skipped.checked_sub(3));
    // Beside a `usize` it is one from the start.
    let n: usize = 2;
    let mut left = 0;
    left += n;
    println!("{}", left.wrapping_sub(4));
}
