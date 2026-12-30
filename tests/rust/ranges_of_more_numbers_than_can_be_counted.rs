// Loops, steps and questions near the ends of `u64` and `i64`.
fn up(from: u64, to: u64) -> Vec<u64> { let mut v = vec![]; for i in from..to { if v.len() == 4 { break; } v.push(i); } v }
fn through(from: u64, to: u64) -> Vec<u64> { let mut v = vec![]; for i in from..=to { if v.len() == 4 { break; } v.push(i); } v }
fn ups(from: usize, n: usize) -> usize { let mut c = 0; for i in from..n { c += i; } c }
fn main() {
    for x in 0..=u64::MAX { if x > 3 { break; } print!("{} ", x); }
    for i in 1..usize::MAX { if i * i > 1000 { println!("{}", i); break; } }
    println!("{:?} {:?}", up(0, u64::MAX), through(5, u64::MAX));
    println!("{:?} {:?}", up(u64::MAX - 2, u64::MAX), through(u64::MAX - 2, u64::MAX));
    println!("{:?} {:?}", up(u64::MAX, 5), through(u64::MAX - 1, 2));
    println!("{:?} {:?}", up((1 << 63) - 2, (1 << 63) + 2), through((1 << 63) - 1, 1 << 63));
    println!("{:?} {:?} {} {}", up(3, 3), through(3, 3), ups(3, 10), ups(10, 3));
    let n = u64::MAX;
    let mut c = 0;
    for i in 0..n { if i == 10 { break; } c += i; }
    for i in 7..=n { if i == 10 { break; } c += i; }
    println!("{}", c);
    for x in (i64::MIN..=i64::MAX).rev() { if x < i64::MAX - 2 { break; } print!("{} ", x); }
    println!();
    for x in (-1..=i64::MAX).rev() { if x < i64::MAX - 2 { break; } print!("{} ", x); }
    println!();
    println!("{:?}", (0..=u64::MAX).step_by(1 << 62).collect::<Vec<_>>());
    println!("{:?}", (0..10i64).step_by(i64::MAX as usize).collect::<Vec<_>>());
    println!("{:?} {:?}", (0..10).step_by(3).collect::<Vec<i32>>(), (0..0).step_by(3).collect::<Vec<i32>>());
    println!("{:?} {:?}", (1..10).rev().collect::<Vec<i32>>(), (1..11).step_by(4).rev().collect::<Vec<i32>>());
    println!("{:?} {:?}", (5..5).rev().collect::<Vec<i32>>(), (5..2).rev().collect::<Vec<i32>>());
    println!("{:?}", (1..=10).rev().step_by(4).collect::<Vec<i32>>());
    println!("{:?}", (0..=255u8).rev().take(2).collect::<Vec<u8>>());
    let r = 3..=7u8;
    println!("{} {} {} {}", r.contains(&3), r.contains(&7), r.contains(&8), r.contains(&2));
    let e = 7..3;
    println!("{} {} {}", e.contains(&5), (0..u64::MAX).contains(&(1 << 63)), (0..=u64::MAX).contains(&u64::MAX));
    println!("{} {}", (i64::MIN..=i64::MAX).contains(&0), (i64::MIN..0).contains(&0));
}
