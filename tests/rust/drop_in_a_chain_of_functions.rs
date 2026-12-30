// Compare with rustc: when a value with a function `drop` goes away.
#![allow(unused)]
struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn chains() {
    let v = vec![Noisy("a1"), Noisy("a22"), Noisy("a3")];
    let kept: Vec<Noisy> = v.into_iter().filter(|n| n.0.len() == 2).collect();
    println!("kept {}", kept.len());
    let names: Vec<usize> = kept
        .into_iter()
        .map(|n| {
            println!("map {}", n.0);
            n.0.len()
        })
        .collect();
    println!("names {:?}", names);
    let w = vec![Noisy("b1"), Noisy("b2")];
    w.into_iter().for_each(|n| println!("each {}", n.0));
    println!("after each");
    let total = vec![Noisy("c1"), Noisy("c22")].into_iter().fold(0, |acc, n| {
        println!("fold {}", n.0);
        acc + n.0.len()
    });
    println!("total {}", total);
}

fn long_chain() {
    let v = vec![Noisy("1"), Noisy("2"), Noisy("3"), Noisy("4")];
    let r: Vec<String> = v
        .into_iter()
        .filter(|n| {
            println!("test {}", n.0);
            n.0 != "2"
        })
        .map(|n| {
            println!("name {}", n.0);
            format!("<{}>", n.0)
        })
        .inspect(|s| println!("made {}", s))
        .collect();
    println!("{:?}", r);
}

fn early_ends() {
    let v = vec![Noisy("1"), Noisy("2"), Noisy("3")];
    let b = v.into_iter().any(|n| n.0 == "2");
    println!("any {}", b);
    let w = vec![Noisy("4"), Noisy("5"), Noisy("6")];
    let f = w.into_iter().find(|n| n.0 == "5");
    println!("found {}", f.is_some());
    let x = vec![Noisy("7"), Noisy("8"), Noisy("9")];
    let t: Vec<Noisy> = x.into_iter().take(1).collect();
    println!("taken {}", t.len());
    let y = vec![Noisy("10"), Noisy("11"), Noisy("12")];
    let s: Vec<Noisy> = y.into_iter().skip(1).collect();
    println!("skipped {}", s.len());
    let z = vec![Noisy("13"), Noisy("14")];
    println!("all {}", z.into_iter().all(|n| n.0.len() == 1));
    let p = vec![Noisy("15"), Noisy("16")];
    println!("pos {:?}", p.into_iter().position(|n| n.0 == "16"));
}

fn filter_map_enumerate() {
    let v = vec![Noisy("1"), Noisy("22"), Noisy("3")];
    let r: Vec<usize> = v.into_iter().filter_map(|n| if n.0.len() == 1 { Some(n.0.len()) } else { None }).collect();
    println!("{:?}", r);
    let w = vec![Noisy("a"), Noisy("b")];
    let e: Vec<(usize, Noisy)> = w.into_iter().enumerate().collect();
    println!("e {}", e.len());
    for (i, n) in e {
        println!("{} {}", i, n.0);
    }
    let z = vec![Noisy("z1"), Noisy("z2"), Noisy("z3")];
    let q = vec![1, 2];
    let pairs: Vec<(Noisy, i32)> = z.into_iter().zip(q).collect();
    println!("pairs {}", pairs.len());
}

fn others_in_the_program() {
    let _g = Noisy("g");
    let v = vec![3, 1, 2];
    let d: Vec<i32> = v.into_iter().map(|x| x * 2).collect();
    println!("{:?}", d);
    let s = vec!["a".to_string(), "b".to_string()];
    let t: Vec<String> = s.into_iter().filter(|x| x != "a").collect();
    println!("{:?}", t);
    let j = vec!["x".to_string(), "y".to_string()].into_iter().map(|x| x + "!").collect::<Vec<_>>().join("-");
    println!("{}", j);
    let n: i32 = (1..5).into_iter().sum();
    println!("{}", n);
    let set: std::collections::BTreeSet<i32> = vec![3, 1, 3].into_iter().collect();
    println!("{:?}", set);
    let m: std::collections::BTreeMap<String, usize> = vec!["k".to_string()].into_iter().map(|k| (k, 1)).collect();
    println!("{:?}", m);
    for (k, v) in m.into_iter().filter(|(_, v)| *v == 1) {
        println!("{} {}", k, v);
    }
}

fn count(v: &Vec<Noisy>) -> usize {
    v.into_iter().map(|n| n.0.len()).sum()
}
fn names(v: &[Noisy]) -> Vec<&'static str> {
    v.iter().map(|n| n.0).collect()
}
fn own(v: Vec<Noisy>) -> usize {
    v.iter().map(|n| n.0.len()).sum()
}
fn f07b_only_looked_at() {
    let v = vec![Noisy("1"), Noisy("22")];
    println!("{} {:?}", count(&v), names(&v));
    println!("{}", own(v));
    println!("end");
}

fn iter_places() {
    let v = vec![Noisy("1"), Noisy("2")];
    for n in v.iter() {
        println!("n {}", n.0);
    }
    println!("mid");
    for (i, n) in v.iter().enumerate() {
        println!("{} {}", i, n.0);
    }
    println!("mid 2");
    let mut w = vec![Noisy("3"), Noisy("4")];
    for n in w.iter_mut() {
        n.0 = "x";
    }
    for (i, n) in w.iter_mut().enumerate() {
        if i == 1 {
            n.0 = "y";
        }
    }
    v.iter().for_each(|n| println!("e {}", n.0));
    let l: Vec<usize> = v.iter().map(|n| n.0.len()).collect();
    println!("end {:?}", l);
}

fn extend() {
    let mut v = vec![Noisy("1"), Noisy("22"), Noisy("3")];
    v.extend(vec![Noisy("8"), Noisy("9")]); println!("{}", v.len());
    println!("end");
}

const K: &str = "k";
fn const_and_static() {
    let v: Vec<Noisy> = (0..3).map(|i| Noisy(if i == 0 { K } else { "other" })).collect();
    println!("{}", v.len());
    let w: Vec<Noisy> = (0..2).map(|_| Noisy("w")).filter(|n| n.0 == "x").collect();
    println!("{}", w.len());
    let n = (0..3).map(|_| Noisy("n")).count();
    println!("{}", n);
    for n in (0..2).map(|i| if i == 0 { Noisy("l0") } else { Noisy("l1") }) {
        println!("in {}", n.0);
    }
    println!("end");
}

fn make(i: i32) -> Noisy {
    println!("make {}", i);
    Noisy(["a", "b", "c"][i as usize])
}
fn acting_find() {
    let w = (0..3).map(|i| make(i)).find(|n| n.0 == "b");
    println!("{}", w.is_some());
    let k: Vec<Noisy> = (0..3).map(|i| make(i)).take(1).collect();
    println!("{}", k.len());
}

fn place_chains() {
    let v = vec![Noisy("a"), Noisy("b"), Noisy("c")];
    let n = v.iter().map(|n| { println!("one {}", n.0); n.0 }).filter(|s| { println!("two {}", s); *s != "b" }).count();
    println!("{}", n);
    let f = v.iter().filter_map(|n| { println!("fm {}", n.0); if n.0 == "b" { None } else { Some(n.0) } }).map(|s| { println!("then {}", s); s.len() }).sum::<usize>();
    println!("{}", f);
    let g = v.iter().map(|n| n.0).find(|s| *s == "b");
    println!("{:?}", g);
    v.iter().map(|n| n.0.len()).for_each(|l| println!("l {}", l));
}

fn into_iter_loop_with_chain() {
    let v = vec![Noisy("a"), Noisy("b"), Noisy("c")];
    for n in v.into_iter().filter(|n| n.0 != "b") {
        println!("in {}", n.0);
    }
    println!("mid");
    let w = vec![Noisy("d"), Noisy("e"), Noisy("f")];
    for (i, n) in w.into_iter().enumerate() {
        if i == 1 {
            println!("stop at {}", n.0);
            break;
        }
    }
    println!("end");
}

fn first_long(v: Vec<Noisy>) -> Option<Noisy> {
    for n in v.into_iter().skip(1) {
        if n.0.len() > 1 {
            return Some(n);
        }
        println!("short {}", n.0);
    }
    None
}
fn return_in_chain_loop() {
    let r = first_long(vec![Noisy("aa"), Noisy("b"), Noisy("cc"), Noisy("dd")]);
    println!("{}", r.unwrap().0);
}

fn main() {
    println!("-- chains");
    chains();
    println!("-- long chain");
    long_chain();
    println!("-- early ends");
    early_ends();
    println!("-- filter map enumerate");
    filter_map_enumerate();
    println!("-- others in the program");
    others_in_the_program();
    println!("-- f07b only looked at");
    f07b_only_looked_at();
    println!("-- iter places");
    iter_places();
    println!("-- extend");
    extend();
    println!("-- const and static");
    const_and_static();
    println!("-- acting find");
    acting_find();
    println!("-- place chains");
    place_chains();
    println!("-- into iter loop with chain");
    into_iter_loop_with_chain();
    println!("-- return in chain loop");
    return_in_chain_loop();
}
