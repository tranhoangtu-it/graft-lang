// Compare with rustc: when a value with a function `drop` goes away.
#![allow(unused)]
struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn n01b_into_iter_loops() {
    let v = vec![Noisy("1"), Noisy("2")];
    for n in v.into_iter() {
        println!("a {}", n.0);
    }
    println!("mid");
    let w = vec![Noisy("3"), Noisy("4")];
    for (i, n) in w.into_iter().enumerate() {
        println!("{} {}", i, n.0);
    }
    println!("end");
}

struct Bag {
    v: Vec<Noisy>,
}
impl Bag {
    fn show(&self) {
        for n in self.v.iter() {
            println!("s {}", n.0);
        }
        for (i, n) in self.v.iter().enumerate() {
            println!("{} {}", i, n.0);
        }
    }
    fn eat(self) {
        for n in self.v.into_iter() {
            println!("eat {}", n.0);
        }
        println!("eaten");
    }
    fn eat_some(self) {
        for n in self.v {
            println!("eat {}", n.0);
            break;
        }
        println!("eaten some");
    }
}
fn iter_loops_of_fields() {
    let b = Bag { v: vec![Noisy("1"), Noisy("2")] };
    b.show();
    b.eat();
    Bag { v: vec![Noisy("3"), Noisy("4")] }.eat_some();
    println!("end");
}

fn loop_body() {
    for i in 0..3 {
        let a = Noisy("a");
        let b = Noisy("b");
        if i == 1 {
            println!("continue");
            continue;
        }
        println!("round {} {} {}", i, a.0, b.0);
    }
    let mut i = 0;
    loop {
        let w = Noisy("w");
        i += 1;
        if i == 2 {
            let deep = Noisy("deep");
            println!("break");
            break;
        }
        println!("loop {}", w.0);
    }
    while i < 4 {
        let _k = Noisy("k");
        i += 1;
    }
    println!("end");
}

fn for_loop_items() {
    let v = vec![Noisy("1"), Noisy("2"), Noisy("3"), Noisy("4")];
    for n in v {
        if n.0 == "2" {
            println!("skip");
            continue;
        }
        if n.0 == "3" {
            println!("stop");
            break;
        }
        println!("item {}", n.0);
    }
    println!("after loop");
    for (i, n) in vec![Noisy("a"), Noisy("b")].into_iter().enumerate() {
        println!("{} {}", i, n.0);
    }
    println!("end");
}

fn main() {
    println!("-- n01b into iter loops");
    n01b_into_iter_loops();
    println!("-- iter loops of fields");
    iter_loops_of_fields();
    println!("-- loop body");
    loop_body();
    println!("-- for loop items");
    for_loop_items();
}
