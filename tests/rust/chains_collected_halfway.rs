fn show(tag: &str, x: i32) -> i32 {
    print!("{}{} ", tag, x);
    x
}
fn main() {
    let v = vec![5, 3, 8, 1];
    let w = vec![9, 8];
    println!(
        "{:?}",
        v.iter()
            .zip(w.iter().map(|x| show("w", *x)))
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        w.iter()
            .zip(v.iter().map(|x| show("v", *x)))
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        w.iter()
            .map(|x| show("w", *x))
            .zip(v.iter().map(|x| show("v", *x)))
            .map(|(a, b)| show("s", a + b))
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        v.iter()
            .zip(w.iter().map(|x| show("w", *x)))
            .take(1)
            .count()
    );
    for (a, b) in w.iter().zip(v.iter().map(|x| show("v", *x))) {
        print!("{} {}; ", a, b);
    }
    println!();
    println!(
        "{:?}",
        v.iter()
            .map(|x| show("m", *x))
            .collect::<Vec<_>>()
            .iter()
            .rev()
            .collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        v.iter()
            .map(|x| show("m", *x))
            .collect::<Vec<_>>()
            .into_iter()
            .max_by_key(|x| show("k", x % 4))
    );
    println!(
        "{}",
        v.iter()
            .map(|x| show("m", *x).to_string())
            .collect::<Vec<_>>()
            .join("+")
    );
    println!(
        "{}",
        v.iter().map(|x| show("m", *x)).collect::<Vec<_>>().len()
    );
    let words: Vec<String> = vec!["b".into(), "a".into()];
    for s in words
        .iter()
        .map(|s| {
            println!("up {}", s);
            s.to_uppercase()
        })
        .collect::<Vec<_>>()
    {
        println!("got {}", s);
    }
    for s in words
        .iter()
        .map(|s| {
            println!("up {}", s);
            s.to_uppercase()
        })
        .collect::<Vec<String>>()
        .iter()
    {
        println!("got {}", s);
    }
    for s in words.iter().map(|s| {
        println!("up {}", s);
        s.to_uppercase()
    }) {
        println!("got {}", s);
    }
}
