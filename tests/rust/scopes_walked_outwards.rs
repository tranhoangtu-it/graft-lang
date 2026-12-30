use std::collections::HashMap;

struct Env<'a> {
    vars: HashMap<String, i32>,
    parent: Option<&'a Env<'a>>,
}

fn lookup(mut env: &Env, name: &str) -> Option<i32> {
    loop {
        if let Some(v) = env.vars.get(name) {
            return Some(*v);
        }
        match env.parent {
            Some(p) => env = p,
            None => return None,
        }
    }
}

fn main() {
    let mut g = Env { vars: HashMap::new(), parent: None };
    g.vars.insert("x".to_string(), 1);
    let mut l = Env { vars: HashMap::new(), parent: Some(&g) };
    l.vars.insert("y".to_string(), 2);
    println!("{:?} {:?} {:?}", lookup(&l, "x"), lookup(&l, "y"), lookup(&l, "z"));
    println!("{}", g.vars.len());
}
