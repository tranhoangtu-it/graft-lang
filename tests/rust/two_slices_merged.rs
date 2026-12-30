fn merge(mut a: &[i32], mut b: &[i32]) -> Vec<i32> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    while !a.is_empty() && !b.is_empty() {
        if a[0] <= b[0] {
            out.push(a[0]);
            a = &a[1..];
        } else {
            out.push(b[0]);
            b = &b[1..];
        }
    }
    out.extend_from_slice(a);
    out.extend_from_slice(b);
    out
}

fn sort(v: &[i32]) -> Vec<i32> {
    if v.len() < 2 {
        return v.to_vec();
    }
    let (l, r) = v.split_at(v.len() / 2);
    merge(&sort(l), &sort(r))
}

fn gcd_len<'a>(mut a: &'a [i32], mut b: &'a [i32]) -> usize {
    while !b.is_empty() {
        let k = a.len() % b.len();
        let t = &a[..k];
        a = b;
        b = t;
    }
    a.len()
}

fn main() {
    let v = vec![5, 3, 8, 1, 9, 2];
    println!("{:?} {:?}", sort(&v), v);
    let x = [0; 12];
    let y = [0; 18];
    println!("{} {} {}", gcd_len(&x, &y), x.len(), y.len());
    let a = [1, 4];
    let b = [2, 3, 5];
    println!("{:?} {:?} {:?}", merge(&a, &b), a, b);
}
