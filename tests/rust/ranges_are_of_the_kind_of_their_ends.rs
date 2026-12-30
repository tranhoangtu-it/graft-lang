// A range and the counter of a loop are of the kind of the ends.
fn squares(n: u32) -> Vec<u32> {
    (0..n).map(|x| x.wrapping_sub(1).wrapping_mul(x)).collect()
}

fn main() {
    let v = vec![10, 20, 30];
    for i in 0..v.len() {
        println!("{} {:?}", i.saturating_sub(1), i.checked_sub(1));
    }
    let n: u32 = 3;
    for i in 0..n {
        println!("{}", i.wrapping_sub(1));
    }
    let m: u8 = 250;
    for i in m..=255 {
        print!("{:?} ", i.checked_add(3));
    }
    println!();
    for i in (0..n).rev() {
        print!("{} ", i.wrapping_sub(1));
    }
    println!();
    for x in 254u8..=255 {
        print!("{} {:?} ", x.wrapping_add(2), x.checked_add(2));
    }
    println!();
    for x in -2i32..1 {
        print!("{} ", x.wrapping_mul(i32::MAX));
    }
    println!();
    let w: Vec<u32> = (0..n).map(|x| x.wrapping_sub(1)).collect();
    println!("{:?} {:?}", w, squares(3));
    let lo: usize = 0;
    println!("{:?}", (lo..3).map(|i| i.checked_sub(1)).collect::<Vec<_>>());
    println!("{:?}", (0..v.len()).rev().map(|i| i.saturating_sub(2)).collect::<Vec<_>>());
    println!("{:?}", (250u8..=255).map(|x| x.wrapping_add(3)).collect::<Vec<_>>());
    println!("{:?}", (0u8..3).map(|x| x.checked_sub(1)).collect::<Vec<_>>());
    println!("{:?}", (126i8..=127).map(|x| x.wrapping_add(1)).collect::<Vec<_>>());
    println!("{:?}", (0u8..10).filter(|x| x % 3 == 0).map(|x| x.wrapping_sub(1)).collect::<Vec<_>>());
    println!("{:?}", (0u8..10).step_by(4).map(|x| x.wrapping_sub(5)).collect::<Vec<_>>());
    println!("{:?}", (0..v.len()).step_by(2).map(|i| i.checked_sub(1)).collect::<Vec<_>>());
    let r: Vec<u8> = (250..=255).collect();
    println!("{:?}", r.iter().map(|x| x.wrapping_add(3)).collect::<Vec<_>>());
    let all: Vec<u8> = (250u8..=255).collect();
    println!("{:?} {}", all, all[5].wrapping_add(1));
    println!("{} {}", (1u8..=5).sum::<u8>().wrapping_add(250), (1u32..=5).product::<u32>().wrapping_sub(121));
    println!("{:?}", (1u8..4).fold(250u8, |a, x| a.wrapping_add(x)));
    println!("{:?} {:?}", (0u8..5).find(|x| x.wrapping_sub(3) == 0), (0..v.len()).find(|&i| v[i] == 30).map(|i| i.checked_sub(3)));
    println!("{} {}", (0u8..5).any(|x| x.checked_sub(4).is_some()), (0..v.len()).all(|i| i.checked_sub(1).is_some()));
    println!("{:?}", (0..v.len()).map(|i| v[i] * 2).collect::<Vec<i32>>());
    println!("{:?}", (0..3).map(|i| i - 5).collect::<Vec<i64>>());
    println!("{:?}", (0u64..3).map(|x| x.wrapping_sub(1)).collect::<Vec<u64>>());
    println!("{:?}", (0u16..3).rev().map(|x| x.wrapping_sub(1)).collect::<Vec<u16>>());
    println!("{}", (0..v.len()).map(|i| i.saturating_sub(1)).sum::<usize>());
    println!("{}", (0..v.len()).filter(|i| i % 2 == 0).count());
}
