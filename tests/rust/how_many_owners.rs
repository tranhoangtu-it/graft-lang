// How many owners a shared value has, asked through places, copies and what functions give.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

struct Job {
    name: Rc<String>,
    size: i32,
}

fn count(value: &Rc<String>) -> usize {
    Rc::strong_count(value)
}

fn main() {
    let a = Rc::new("a".to_string());
    let all = vec![a.clone(), Rc::new("b".to_string())];

    // Another name for the same place, however often.
    let first = &all[0];
    let same = first;
    let again = same;
    println!("{} {} {}", count(first), Rc::strong_count(same), count(again));
    println!("{}", again);

    // What `cloned` gives is an owner more.
    let mine = all.first().cloned().unwrap();
    println!("{} {}", Rc::strong_count(&mine), count(&a));
    let found = all.iter().find(|x| x.as_str() == "b").cloned();
    println!("{:?} {}", found, count(&all[1]));
    drop(mine);
    drop(found);
    println!("{} {}", count(&a), count(&all[1]));

    // Lists of their own.
    let jobs: Vec<Job> = all.iter().map(|x| Job { name: x.clone(), size: 1 }).collect();
    for job in &jobs {
        println!("{} {} {}", job.name, job.size, Rc::strong_count(&job.name));
    }
    let copies: Vec<Rc<String>> = all.iter().filter(|x| x.len() == 1).cloned().collect();
    println!("{} {}", count(&copies[0]), copies.len());
    for x in copies.into_iter() {
        println!("{}", Rc::strong_count(&x));
    }

    let mut by_name: HashMap<String, Rc<RefCell<i32>>> = HashMap::new();
    let shared = Rc::new(RefCell::new(5));
    by_name.insert("x".to_string(), Rc::clone(&shared));
    let got = by_name.get("x").cloned().unwrap();
    *got.borrow_mut() += 1;
    println!("{} {}", Rc::strong_count(&got), shared.borrow());
    let kept = by_name.entry("y".to_string()).or_insert_with(|| Rc::clone(&shared));
    println!("{}", Rc::strong_count(kept));
    let gone = by_name.remove("x").unwrap();
    println!("{} {}", Rc::strong_count(&gone), gone.borrow());
}
