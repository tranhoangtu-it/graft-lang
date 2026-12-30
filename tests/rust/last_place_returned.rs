#[derive(Debug)]
struct T {
    v: i32,
    kids: Vec<T>,
}

fn last_mut(mut t: &mut T) -> &mut T {
    while !t.kids.is_empty() {
        t = t.kids.last_mut().unwrap();
    }
    t
}

fn first(mut t: &T) -> &T {
    while let Some(k) = t.kids.first() {
        t = k;
    }
    t
}

fn main() {
    let mut t = T { v: 1, kids: vec![T { v: 2, kids: vec![] }, T { v: 3, kids: vec![T { v: 4, kids: vec![] }] }] };
    last_mut(&mut t).v = 40;
    last_mut(&mut t).kids.push(T { v: 5, kids: vec![] });
    println!("{} {:?}", first(&t).v, t);
}
