fn find_lo_hi(v: &[i32], target: i32) -> Option<usize> {
    let (mut lo, mut hi) = (0, v.len());
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if v[mid] == target {
            return Some(mid);
        } else if v[mid] < target {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    None
}

fn find_by_slices(mut v: &[i32], target: i32) -> Option<usize> {
    let mut base = 0;
    while !v.is_empty() {
        let mid = v.len() / 2;
        if v[mid] == target {
            return Some(base + mid);
        } else if v[mid] < target {
            base += mid + 1;
            v = &v[mid + 1..];
        } else {
            v = &v[..mid];
        }
    }
    None
}

fn main() {
    let sorted = vec![2, 4, 6, 8, 10, 12, 14, 16];
    for t in [2, 7, 12, 16, 20] {
        println!("{} {:?} {:?}", t, find_lo_hi(&sorted, t), find_by_slices(&sorted, t));
    }
    println!("{:?}", sorted);
}
