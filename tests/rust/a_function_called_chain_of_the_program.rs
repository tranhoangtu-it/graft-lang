// `chain`, `zip` and `take` are functions of the program here and take one value.
use std::error::Error;

fn chain(error: &dyn Error) -> Vec<String> {
    let mut messages = vec![error.to_string()];
    let mut current = error.source();
    while let Some(e) = current {
        messages.push(e.to_string());
        current = e.source();
    }
    messages
}

fn zip(n: usize) -> Vec<usize> {
    (0..n).collect()
}

fn main() {
    let e: Box<dyn Error> = "z".parse::<i32>().unwrap_err().into();
    for (i, m) in chain(e.as_ref()).iter().enumerate() {
        println!("{i} {m}");
    }
    let names = ["a", "b", "c"];
    for (n, m) in names.iter().zip(chain(e.as_ref())) {
        println!("{n} {m}");
    }
    for (a, b) in zip(3).into_iter().zip(names) {
        println!("{a} {b}");
    }
    println!("{}", zip(4).iter().zip(chain(e.as_ref()).iter()).count());
}
