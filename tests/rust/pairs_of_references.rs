fn climb(n: usize) -> u64 {
    let (mut x, mut y) = (vec![1u64; 4], vec![0u64; 4]);
    let (mut prev, mut cur) = (&mut x, &mut y);
    for _ in 0..n {
        for i in 0..4 {
            cur[i] = prev[i] + if i > 0 { prev[i - 1] } else { 0 };
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    let r = prev[3];
    println!("{:?} {:?}", x, y);
    r
}

fn main() {
    let mut x = vec![1];
    let mut y = vec![2];
    {
        let (mut a, mut b) = (&mut x, &mut y);
        std::mem::swap(&mut a, &mut b);
        a.push(3);
        b.push(4);
    }
    println!("{:?} {:?}", x, y);
    println!("{} {}", climb(3), climb(4));
    let (mut m, mut n) = (1, 2);
    {
        let (mut p, mut q, k) = (&mut m, &mut n, 5);
        *p += k;
        (p, q) = (q, p);
        *p += k * 10;
        (*p, *q) = (*q, *p);
        *q += 1;
    }
    println!("{} {}", m, n);
}
