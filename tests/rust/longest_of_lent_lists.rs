fn longest<'a>(mut best: &'a mut Vec<i32>, all: &'a mut Vec<Vec<i32>>) -> usize {
    for v in all.iter_mut() {
        if v.len() > best.len() {
            best = v;
        }
    }
    best.push(0);
    best.len()
}

fn two<'a>(mut a: &'a mut i32, b: &'a mut i32, c: &'a mut i32, n: i32) {
    *b += 1;
    *c += 1;
    if n == 1 {
        a = b;
    } else if n == 2 {
        a = c;
    }
    *a *= 10;
}

fn main() {
    let mut v = vec![1];
    let mut all = vec![vec![1, 2], vec![1, 2, 3], vec![]];
    println!("{} {:?} {:?}", longest(&mut v, &mut all), v, all);
    let (mut x, mut y, mut z) = (1, 2, 3);
    for n in 0..3 {
        two(&mut x, &mut y, &mut z, n);
        println!("{} {} {}", x, y, z);
    }
}
