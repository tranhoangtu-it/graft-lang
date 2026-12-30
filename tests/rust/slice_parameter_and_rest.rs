fn sum(mut v: &[i32]) -> i32 {
    let mut total = 0;
    while let Some((first, rest)) = v.split_first() {
        total += first;
        v = rest;
    }
    total
}

fn count_from(mut v: &[i32], from: i32) -> usize {
    while !v.is_empty() && v[0] < from {
        v = &v[1..];
    }
    v.len()
}

fn last_two(mut v: &[i32]) -> &[i32] {
    while v.len() > 2 {
        v = &v[1..];
    }
    v
}

fn main() {
    let nums = vec![1, 2, 3, 4, 5];
    println!("{} {:?}", sum(&nums), nums);
    println!("{} {:?}", count_from(&nums, 3), nums);
    println!("{:?} {:?}", last_two(&nums), nums);
    let arr = [7, 8, 9];
    println!("{} {} {:?} {:?}", sum(&arr), count_from(&arr, 9), last_two(&arr), arr);
}
