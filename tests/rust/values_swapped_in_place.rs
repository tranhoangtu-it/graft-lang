fn main() {
    let (mut x, mut y) = (3, 4);
    let turn = |a: &mut i32, b: &mut i32| std::mem::swap(a, b);
    turn(&mut x, &mut y);
    println!("{} {}", x, y);
    let mut v = vec![1, 2, 3];
    let mut other = vec![9];
    let mut names = vec![String::from("a"), String::from("b")];
    names[0].push('!');
    for x in v.iter_mut() {
        *x += 1;
        std::mem::swap(x, &mut other[0]);
    }
    println!("{:?} {:?} {:?}", v, other, names);
    let old = std::mem::take(&mut names);
    std::mem::swap(&mut v, &mut other);
    println!("{:?} {:?} {:?} {:?}", old, names, v, other);
    let (a, b) = (&mut x, &mut y);
    std::mem::swap(a, b);
    *a += 1;
    println!("{} {}", x, y);
}
