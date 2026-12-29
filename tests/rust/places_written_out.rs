use std::collections::HashMap;
#[derive(Debug, Clone, PartialEq)]
struct P {
    a: i32,
    b: String,
}
fn biggest(v: &mut Vec<P>) -> &mut P {
    let i = v.len() - 1;
    &mut v[i]
}
fn main() {
    let mut v = vec![1, 2, 3];
    println!("{:?}", v.get_mut(1));
    println!("{:?} {}", v.first_mut(), 7);
    let mut m: HashMap<String, Vec<i32>> = HashMap::new();
    m.insert("a".into(), vec![1]);
    println!("{:?}", m.get_mut("a"));
    println!("{:?}", m.get_mut("b"));
    println!("{:?} {}", m.entry("c".to_string()).or_insert(vec![4, 5]), 1);
    let mut n: HashMap<i32, i32> = HashMap::new();
    println!("{}", n.entry(1).or_insert(4));
    println!("{:>4}|{:?}", n.entry(2).or_insert(5), 1);
    let s = format!("{}", n.entry(3).or_insert(6));
    println!("{s}");
    println!("{}", n.entry(3).or_insert(6).to_string());
    assert_eq!(*n.entry(3).or_insert(0), 6);
    let mut p = vec![
        P {
            a: 1,
            b: "x".into(),
        },
        P {
            a: 2,
            b: "y".into(),
        },
    ];
    println!("{:?}", p.last_mut());
    println!("{:?} {}", biggest(&mut p), 3);
    println!("{}", biggest(&mut p).b);
    let c = biggest(&mut p).clone();
    println!("{:?} {}", c, c == p[1]);
    let mut o = Some(5);
    println!("{:?}", o.as_mut());
    println!("{}", o.get_or_insert_with(|| 4));
    if let Some(x) = o.as_mut() {
        println!("{x} {x:?}");
    }
    println!("{} {}", p[0].a, p[0].b);
}
