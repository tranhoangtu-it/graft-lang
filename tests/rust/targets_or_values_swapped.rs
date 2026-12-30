fn join<'a>(mut long: &'a mut Vec<i32>, mut short: &'a mut Vec<i32>) -> usize {
    if short.len() > long.len() {
        std::mem::swap(&mut long, &mut short);
    }
    long.append(short);
    long.push(-1);
    long.len()
}

fn by_value(a: &mut Vec<i32>, b: &mut Vec<i32>) {
    std::mem::swap(a, b);
}

fn stars(a: &mut i32, b: &mut i32) {
    (*a, *b) = (*b, *a);
}

fn main() {
    let mut v = vec![1];
    let mut w = vec![2, 3];
    println!("{} {:?} {:?}", join(&mut v, &mut w), v, w);
    by_value(&mut v, &mut w);
    println!("{:?} {:?}", v, w);
    let (mut x, mut y) = (1, 2);
    stars(&mut x, &mut y);
    println!("{} {}", x, y);
    let mut a = &mut x;
    let mut b = &mut y;
    (*a, *b) = (*b, *a);
    *a += 10;
    std::mem::swap(&mut a, &mut b);
    *a += 100;
    std::mem::swap(a, b);
    println!("{} {}", x, y);
}
