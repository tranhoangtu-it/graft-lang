// Ranges with more numbers than fit into a list give those that are asked for.
const LIMIT: u64 = 2_000_000_000;

fn is_prime(n: u64) -> bool {
    n > 1 && (2..).take_while(|d| d * d <= n).all(|d| n % d != 0)
}

fn main() {
    println!("{:?}", (1..u64::MAX).filter(|n| is_prime(*n)).take(5).collect::<Vec<_>>());
    println!("{:?}", (1..=1_000_000_000u64).map(|x| x * x).take_while(|x| *x < 50).collect::<Vec<_>>());
    println!("{:?} {:?}", (0..LIMIT).nth(7), (0..LIMIT).skip(5).step_by(3).next());
    println!("{:?} {:?}", (1..LIMIT).position(|x| x == 9), (1..LIMIT).rev().map(|x| x * 3).find(|x| x % 10 == 1));
    println!("{:?} {}", (1..LIMIT).rev().take(2).collect::<Vec<_>>(), (0..LIMIT).take(1000).sum::<u64>());
    println!("{:?}", (1..=10u64.pow(12)).flat_map(|x| vec![x, x * 10]).take(5).collect::<Vec<_>>());
    println!("{:?} {:?}", (0..LIMIT).last(), (1..=LIMIT).max());
    println!("{:?} {:?}", (0..=u64::MAX).last(), (i64::MIN..=i64::MAX).min());
    let pairs: Vec<(usize, char)> = (0..usize::MAX).zip("abc".chars()).collect();
    println!("{:?}", pairs);
    for (c, i) in "ab".chars().zip(1..=1_000_000_000u32) {
        println!("{c}{i}");
    }
    for x in (1..LIMIT).map(|x| x * 2) {
        if x > 5 {
            break;
        }
        println!("{x}");
    }
    let mut ids = 0..u32::MAX;
    println!("{:?} {:?}", ids.next(), ids.next());
    println!("{:?} {:?}", ids.by_ref().take(3).collect::<Vec<_>>(), ids.any(|x| x == 9));
    println!("{:?} {:?}", ids.find(|x| x % 20 == 0), ids.position(|x| x == 24));
    let rest: Vec<u32> = ids.take(2).collect();
    println!("{:?}", rest);
    let r = 0..LIMIT;
    println!("{:?} {:?} {}", r.clone().take(2).collect::<Vec<u64>>(), r.clone().nth(3), r.contains(&5));
    println!("{:?}", r);
}
