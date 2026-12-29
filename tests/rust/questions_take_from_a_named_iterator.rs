use std::collections::VecDeque;
fn main() {
    let v = vec![3, 1, 4, 1, 5, 9, 2, 6];
    let mut it = v.iter();
    println!("{} {:?}", it.any(|&x| x == 4), it.next());
    println!("{:?} {:?}", it.find(|&&x| x > 4), it.position(|&x| x == 2));
    println!("{:?} {:?}", it.nth(0), it.next());
    let mut words = "a bb ccc dddd eeeee".split(' ');
    println!("{} {:?}", words.all(|w| w.len() < 3), words.next());
    println!(
        "{:?} {:?}",
        words.find_map(|w| if w.len() > 4 { Some(w.len()) } else { None }),
        words.next()
    );
    let mut chars = "x=12;y=7".chars();
    let key: String = chars.by_ref().take_while(|c| *c != '=').collect();
    println!("{key} {:?} {:?}", chars.nth(1), chars.collect::<String>());
    let mut args = vec!["prog".to_string(), "-v".to_string(), "file".to_string()].into_iter();
    args.next();
    println!("{} {:?}", args.any(|a| a == "-v"), args.next());
    let mut d: VecDeque<i32> = (1..6).collect();
    println!(
        "{} {} {:?}",
        d.iter().any(|x| *x == 3),
        d.iter().all(|x| *x > 0),
        d.iter().position(|x| *x == 4)
    );
    d.pop_front();
    println!("{:?} {}", d, d.len());
    let s = String::from("hello");
    let mut t = s.clone();
    t.push('!');
    println!("{:?} {:?}", t.find('l'), s.find("lo"));
    let mut n = (1..10).filter(|x| x % 2 == 1);
    println!(
        "{:?} {:?} {:?}",
        n.position(|x| x == 5),
        n.next(),
        n.all(|x| x > 100)
    );
    println!("{:?}", n.next());
}
