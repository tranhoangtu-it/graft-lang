#[derive(Debug, Clone)]
struct P { name: String, age: u32, w: f64 }
fn main() {
    let words = vec!["pear".to_string(), "fig".to_string(), "banana".to_string(), "kiwi".to_string()];
    let mut longest = &words[0];
    let mut before = &words[0];
    for w in &words { if w.len() > longest.len() { before = &longest; longest = &w; } }
    println!("{} {}", longest, before);
    let mut best = &words[1]; for w in words.iter() { if w > best { best = w; } } println!("{best}");
    let nums = [3, 9, 2, 11, 5];
    let mut max = &nums[0]; let mut prev = &nums[0];
    for n in &nums { if n > max { prev = max; max = &n; } }
    println!("{} {}", max, prev);
    let people = vec![P { name: "a".into(), age: 3, w: 1.5 }, P { name: "b".into(), age: 9, w: 0.5 }, P { name: "c".into(), age: 5, w: 2.5 }];
    let mut oldest = &people[0]; let mut second = &people[0];
    for p in &people { if p.age > oldest.age { second = oldest; oldest = &p; } }
    println!("{} {} {:?}", oldest.name, second.name, oldest);
    let mut i = 0; let mut cur = &people[i]; let mut seen = vec![];
    while i + 1 < people.len() { seen.push(cur.name.clone()); i += 1; cur = &people[i]; }
    println!("{:?} {}", seen, cur.w);
    let mut text: &str = "none"; for w in &words { if w.starts_with('k') { text = &w; } } println!("{text}");
    let a = Some(P { name: "z".into(), age: 1, w: 0.0 }); let b: Option<P> = None;
    let mut at = &b; if at.is_none() { at = &a; } println!("{}", at.as_ref().map(|p| p.age).unwrap_or(0));
    let (mut x, mut y) = (vec![1], vec![2, 3]);
    { let mut t = &mut x; t.push(5); if t.len() > 1 { t = &mut y; } t.push(6); *t = vec![t.len() as i32]; }
    println!("{:?} {:?}", x, y);
}
