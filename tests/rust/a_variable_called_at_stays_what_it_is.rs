// A variable called `at` keeps its meaning in what is done to the elements that are looked for.
fn main() {
    let at: i64 = 100;
    let mut v = vec![1, 2, 3, 4, 5, 6];
    for x in v.iter_mut().filter(|x| **x > 2) {
        *x += at;
    }
    let n = [1, 2, 3];
    for (x, y) in v.iter_mut().zip(n.iter()) {
        *x = y + at;
    }
    for c in v.chunks_mut(4) {
        c[0] += at;
    }
    if let Some(x) = v.iter_mut().filter(|x| **x != at + 3).max_by_key(|x| (**x - at).abs()) {
        *x = at;
    }
    println!("{:?} {at}", v);
}
