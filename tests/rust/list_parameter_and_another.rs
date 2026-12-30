fn bigger_len<'a>(mut a: &'a Vec<i32>, b: &'a Vec<i32>) -> usize {
    if b.len() > a.len() {
        a = b;
    }
    a.len()
}

fn push_into<'a>(mut v: &'a mut Vec<i32>, other: &'a mut Vec<i32>) {
    if other.len() > 1 {
        v = other;
    }
    v.push(2);
}

fn main() {
    let small = vec![1];
    let large = vec![1, 2, 3];
    println!("{}", bigger_len(&small, &large));
    println!("{:?} {:?}", small, large);
    let mut v1 = vec![0];
    let mut v2 = vec![0, 0];
    push_into(&mut v1, &mut v2);
    println!("{:?} {:?}", v1, v2);
}
