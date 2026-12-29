fn merge_sort<T: PartialOrd + Copy>(v: &mut [T]) {
    let n = v.len();
    if n < 2 { return; }
    let mid = n / 2;
    merge_sort(&mut v[..mid]);
    merge_sort(&mut v[mid..]);
    let mut out = Vec::with_capacity(n);
    let (mut i, mut j) = (0, mid);
    while i < mid && j < n { if v[i] <= v[j] { out.push(v[i]); i += 1; } else { out.push(v[j]); j += 1; } }
    out.extend_from_slice(&v[i..mid]);
    out.extend_from_slice(&v[j..]);
    v.copy_from_slice(&out);
}
fn quick_sort<T: Ord>(v: &mut [T]) {
    if v.len() <= 1 { return; }
    let p = partition(v);
    quick_sort(&mut v[..p]);
    quick_sort(&mut v[p + 1..]);
}
fn partition<T: Ord>(v: &mut [T]) -> usize {
    let hi = v.len() - 1;
    let mut store = 0;
    for i in 0..hi { if v[i] < v[hi] { v.swap(i, store); store += 1; } }
    v.swap(store, hi);
    store
}
fn range_sort(a: &mut Vec<i64>, lo: isize, hi: isize) {
    if lo >= hi { return; }
    let pivot = a[((lo + hi) / 2) as usize];
    let (mut i, mut j) = (lo, hi);
    while i <= j {
        while a[i as usize] < pivot { i += 1; }
        while a[j as usize] > pivot { j -= 1; }
        if i <= j { a.swap(i as usize, j as usize); i += 1; j -= 1; }
    }
    range_sort(a, lo, j);
    range_sort(a, i, hi);
}
fn radix(v: &mut Vec<u32>) {
    for shift in (0..32).step_by(8) {
        let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); 256];
        for &x in v.iter() { buckets[(x >> shift) as usize & 0xff].push(x); }
        *v = buckets.into_iter().flatten().collect();
    }
}
fn is_sorted<T: PartialOrd>(v: &[T]) -> bool { v.windows(2).all(|w| w[0] <= w[1]) }
fn main() {
    let mut seed = 7u32;
    let mut rnd = |n: u32| { seed = seed.wrapping_mul(1103515245).wrapping_add(12345); (seed >> 16) % n };
    let data: Vec<u32> = (0..40).map(|_| rnd(100)).collect();
    let mut a = data.clone(); merge_sort(&mut a);
    let mut b = data.clone(); quick_sort(&mut b);
    let mut c: Vec<i64> = data.iter().map(|&x| x as i64 - 50).collect(); let n = c.len() as isize; range_sort(&mut c, 0, n - 1);
    let mut d = data.clone(); radix(&mut d);
    println!("{:?}", a);
    println!("{} {} {}", a == b, is_sorted(&c), a == d);
    let mut f = vec![2.5, -1.0, 9.0]; merge_sort(&mut f); println!("{:?}", f);
    let mut w = vec!["pear".to_string(), "fig".into(), "apple".into()]; quick_sort(&mut w); println!("{:?}", w);
    let mut parts = [9, 8, 7, 6, 5, 4];
    parts[2..].sort(); parts[..3].reverse(); parts[1..=2].fill(0);
    println!("{:?}", parts);
}
