// `find`, `any`, `all` and `position` take what they look at.
fn main() {
    let mut r = 1..=10;
    let f = r.find(|x| x % 4 == 0);
    let s: i32 = r.sum();
    println!("{:?} {}", f, s);
    let mut r = 1..20;
    println!("{:?} {:?}", r.find(|x| x % 5 == 0), r.find(|x| x % 5 == 0));
    let mut r = 0..10;
    while let Some(p) = r.position(|x| x % 3 == 2) {
        print!("{} ", p);
    }
    println!();
    let mut r = 1..=6;
    println!("{} {} {:?}", r.any(|x| x == 2), r.all(|x| x < 4), r.next());
    let r = 1..9;
    println!("{} {:?} {:?}", r.clone().any(|x| x == 2), r, r.contains(&8));
}
