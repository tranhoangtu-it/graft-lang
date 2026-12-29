fn announce(prefix: String) -> Box<dyn Fn(&str)> { Box::new(move |m| println!("{}: {}", prefix, m)) }
fn main() {
    let say = announce("log".to_string());
    say("one"); say("two");
    let all: Vec<Box<dyn Fn(&str)>> = vec![announce("a".into()), announce("b".into()), Box::new(|m| println!("plain {m}"))];
    for f in all.iter() { f("x"); }
    let done: Vec<usize> = all.iter().enumerate().map(|(i, f)| { f("y"); i }).take(2).collect();
    println!("{:?}", done);
    let r: Vec<i32> = all.iter().map(|f| { f("z"); 1 }).take(1).collect();
    println!("{:?}", r);
}
