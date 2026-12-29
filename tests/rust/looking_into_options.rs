#[derive(Debug, Clone)]
struct Node {
    v: i32,
    next: Option<Box<Node>>,
    name: Option<String>,
    tags: Option<Vec<i32>>,
}
struct Tree {
    root: Option<Box<T>>,
}
struct T {
    k: i32,
    l: Option<Box<T>>,
    r: Option<Box<T>>,
}
fn depth(t: &Option<Box<T>>) -> usize {
    match t {
        None => 0,
        Some(b) => 1 + depth(&b.l).max(depth(&b.r)),
    }
}
fn main() {
    let list = Node {
        v: 1,
        next: Some(Box::new(Node {
            v: 2,
            next: Some(Box::new(Node {
                v: 3,
                next: None,
                name: None,
                tags: Some(vec![7]),
            })),
            name: Some("two".into()),
            tags: None,
        })),
        name: Some("one".to_string()),
        tags: None,
    };
    println!("{}", list.next.as_ref().unwrap().v);
    println!("{:?}", list.next.as_ref().unwrap().name);
    println!("{}", list.next.as_ref().unwrap().next.as_ref().unwrap().v);
    println!(
        "{:?}",
        list.next
            .as_ref()
            .unwrap()
            .next
            .as_ref()
            .unwrap()
            .tags
            .as_ref()
            .unwrap()
    );
    println!("{}", list.name.as_ref().unwrap());
    println!("{}", list.name.as_ref().unwrap().len());
    println!("{}", list.name.as_deref().unwrap().to_uppercase());
    let second = list.next.as_ref().unwrap();
    println!("{} {}", second.v, list.v);
    let mut at = &list;
    let mut sum = at.v;
    while at.next.is_some() {
        at = at.next.as_ref().unwrap();
        sum += at.v;
    }
    println!("{sum}");
    let mut cur = list.next.as_ref();
    while let Some(n) = cur {
        print!("{} ", n.v);
        cur = n.next.as_ref();
    }
    println!();
    let r: Result<String, i32> = Ok("fine".to_string());
    println!("{} {}", r.as_ref().unwrap(), r.is_ok());
    let t = Tree {
        root: Some(Box::new(T {
            k: 5,
            l: Some(Box::new(T {
                k: 2,
                l: None,
                r: None,
            })),
            r: None,
        })),
    };
    println!(
        "{} {} {}",
        t.root.as_ref().unwrap().k,
        t.root.as_ref().unwrap().l.as_ref().expect("left").k,
        depth(&t.root)
    );
    let x: Option<i32> = Some(4);
    println!("{}", x.as_ref().unwrap() + 1);
    let copy = list.name.as_ref().unwrap().clone();
    println!("{copy}");
    let mut m = std::collections::HashMap::new();
    println!(
        "{:?} {:?} {:?}",
        m.insert("a", 1),
        m.insert("a", 2),
        m.get("a")
    );
    m.retain(|_, v| *v > 5);
    println!("{}", m.len());
    let mut hist: std::collections::BTreeMap<i32, Vec<i32>> = std::collections::BTreeMap::new();
    for i in 0..6 {
        hist.entry(i % 3).or_default().push(i);
    }
    hist.retain(|k, v| *k != 1 && v.len() == 2);
    println!("{hist:?}");
}
