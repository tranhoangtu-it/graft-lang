// A small interpreter with builtin functions as objects and a shape for errors
use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
enum Value { Num(f64), Text(String), List(Vec<Value>), Nil }

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Num(n) => write!(f, "{}", n),
            Value::Text(t) => write!(f, "{}", t),
            Value::List(all) => {
                write!(f, "[")?;
                for (i, v) in all.iter().enumerate() { if i > 0 { write!(f, " ")?; } write!(f, "{}", v)?; }
                write!(f, "]")
            }
            Value::Nil => write!(f, "nil"),
        }
    }
}

trait Callable {
    fn arity(&self) -> Option<usize>;
    fn call(&self, args: &[Value], env: &Env) -> Result<Value, String>;
    fn help(&self) -> String { "no help".to_string() }
}

struct Sum;
struct Join { between: String }
struct Partial { name: String, first: Vec<Value> }
struct Length;

impl Callable for Sum {
    fn arity(&self) -> Option<usize> { None }
    fn call(&self, args: &[Value], _env: &Env) -> Result<Value, String> {
        let mut sum = 0.0;
        for a in args { match a { Value::Num(n) => sum += n, other => return Err(format!("cannot add {}", other)) } }
        Ok(Value::Num(sum))
    }
    fn help(&self) -> String { "adds numbers".into() }
}
impl Callable for Join {
    fn arity(&self) -> Option<usize> { None }
    fn call(&self, args: &[Value], _env: &Env) -> Result<Value, String> {
        Ok(Value::Text(args.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(&self.between)))
    }
}
impl Callable for Length {
    fn arity(&self) -> Option<usize> { Some(1) }
    fn call(&self, args: &[Value], _env: &Env) -> Result<Value, String> {
        match &args[0] {
            Value::Text(t) => Ok(Value::Num(t.len() as f64)),
            Value::List(l) => Ok(Value::Num(l.len() as f64)),
            _ => Ok(Value::Nil),
        }
    }
}
impl Callable for Partial {
    fn arity(&self) -> Option<usize> { None }
    fn call(&self, args: &[Value], env: &Env) -> Result<Value, String> {
        let mut all = self.first.clone();
        all.extend_from_slice(args);
        env.call(&self.name, &all)
    }
    fn help(&self) -> String { format!("{} with {} given", self.name, self.first.len()) }
}

struct Env { functions: HashMap<String, Box<dyn Callable>> }

impl Env {
    fn new() -> Env {
        let mut functions: HashMap<String, Box<dyn Callable>> = HashMap::new();
        functions.insert("sum".to_string(), Box::new(Sum));
        functions.insert("join".to_string(), Box::new(Join { between: "-".to_string() }));
        functions.insert("len".to_string(), Box::new(Length));
        Env { functions }
    }
    fn define(&mut self, name: &str, f: Box<dyn Callable>) { self.functions.insert(name.to_string(), f); }
    fn call(&self, name: &str, args: &[Value]) -> Result<Value, String> {
        let f = match self.functions.get(name) { Some(f) => f, None => return Err(format!("unknown function {}", name)) };
        if let Some(n) = f.arity() { if n != args.len() { return Err(format!("{} takes {} argument(s), not {}", name, n, args.len())); } }
        f.call(args, self)
    }
}

fn parse(line: &str) -> Vec<Value> {
    line.split(' ').filter(|w| !w.is_empty()).map(|w| match w.parse::<f64>() { Ok(n) => Value::Num(n), Err(_) => Value::Text(w.to_string()) }).collect()
}

fn main() {
    let mut env = Env::new();
    env.define("add10", Box::new(Partial { name: "sum".to_string(), first: vec![Value::Num(10.0)] }));
    env.define("deep", Box::new(Partial { name: "add10".to_string(), first: vec![Value::Num(0.5)] }));
    for line in ["sum 1 2 3.5", "join a b 3", "len hello", "len a b", "add10 5", "deep 1", "sum x", "what 1"] {
        let words = parse(line);
        let name = words[0].to_string();
        match env.call(&name, &words[1..]) {
            Ok(v) => println!("{} => {}", line, v),
            Err(e) => println!("{} => error: {}", line, e),
        }
    }
    println!("{:?}", env.call("len", &[Value::List(vec![Value::Nil, Value::Num(1.0)])]));
    println!("{}", Value::List(vec![Value::Num(1.5), Value::Text("t".into()), Value::Nil]));
    let mut names: Vec<&String> = env.functions.keys().collect();
    names.sort();
    for n in names { println!("{}: {}", n, env.functions[n].help()); }
}
