fn main() {
    let mut x = vec![1];
    let mut y = vec![2];
    {
        let mut a = &mut x;
        let mut b = &mut y;
        a.push(10);
        std::mem::swap(&mut a, &mut b);
        a.push(20);
        b.push(30);
    }
    println!("{:?} {:?}", x, y);
}
