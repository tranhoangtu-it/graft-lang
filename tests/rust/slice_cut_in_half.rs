fn main() {
    let nums = vec![1, 2, 3, 4];
    let mut slice = &nums[..];
    let mut steps = 0;
    while slice.len() > 1 {
        slice = &slice[slice.len() / 2..];
        steps += 1;
    }
    println!("{} {:?} {:?}", steps, slice, nums);
}
