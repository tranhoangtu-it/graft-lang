use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
enum Value { Null, Bool(bool), Num(f64), Str(String), List(Vec<Value>), Object(Vec<(String, Value)>) }

struct Parser<'a> { chars: std::iter::Peekable<std::str::Chars<'a>>, line: usize }

type PResult<T> = Result<T, String>;

impl<'a> Parser<'a> {
    fn new(text: &'a str) -> Self { Parser { chars: text.chars().peekable(), line: 1 } }
    fn skip_ws(&mut self) {
        while let Some(&c) = self.chars.peek() {
            if c == '\n' { self.line += 1; }
            if c.is_whitespace() { self.chars.next(); } else { break; }
        }
    }
    fn expect(&mut self, want: char) -> PResult<()> {
        self.skip_ws();
        match self.chars.next() {
            Some(c) if c == want => Ok(()),
            Some(c) => Err(format!("line {}: expected '{}', found '{}'", self.line, want, c)),
            None => Err(format!("line {}: expected '{}', found end", self.line, want)),
        }
    }
    fn value(&mut self) -> PResult<Value> {
        self.skip_ws();
        match self.chars.peek().copied() {
            None => Err("unexpected end".to_string()),
            Some('{') => self.object(),
            Some('[') => self.list(),
            Some('"') => self.string().map(Value::Str),
            Some(c) if c.is_ascii_digit() || c == '-' => self.number(),
            Some(c) if c.is_alphabetic() => {
                let mut word = String::new();
                while let Some(c) = self.chars.next_if(|c| c.is_alphanumeric()) { word.push(c); }
                match word.as_str() { "true" => Ok(Value::Bool(true)), "false" => Ok(Value::Bool(false)), "null" => Ok(Value::Null), other => Err(format!("unknown word {other:?}")) }
            }
            Some(c) => Err(format!("unexpected '{}'", c)),
        }
    }
    fn string(&mut self) -> PResult<String> {
        self.expect('"')?;
        let mut out = String::new();
        loop {
            match self.chars.next().ok_or("unterminated string")? {
                '"' => return Ok(out),
                '\\' => match self.chars.next() { Some('n') => out.push('\n'), Some(c) => out.push(c), None => return Err("bad escape".into()) },
                c => out.push(c),
            }
        }
    }
    fn number(&mut self) -> PResult<Value> {
        let mut s = String::new();
        while let Some(&c) = self.chars.peek() { if c.is_ascii_digit() || matches!(c, '-' | '.' | 'e') { s.push(c); self.chars.next(); } else { break; } }
        s.parse::<f64>().map(Value::Num).map_err(|e| format!("{s}: {e}"))
    }
    fn list(&mut self) -> PResult<Value> {
        self.expect('[')?;
        let mut items = vec![];
        loop {
            self.skip_ws();
            if self.chars.peek() == Some(&']') { self.chars.next(); return Ok(Value::List(items)); }
            if !items.is_empty() { self.expect(',')?; }
            items.push(self.value()?);
        }
    }
    fn object(&mut self) -> PResult<Value> {
        self.expect('{')?;
        let mut fields = Vec::new();
        loop {
            self.skip_ws();
            if self.chars.peek() == Some(&'}') { self.chars.next(); break; }
            if !fields.is_empty() { self.expect(',')?; self.skip_ws(); }
            let key = self.string()?;
            self.expect(':')?;
            fields.push((key, self.value()?));
        }
        Ok(Value::Object(fields))
    }
}

impl Value {
    fn get(&self, key: &str) -> Option<&Value> { if let Value::Object(f) = self { f.iter().find(|(k, _)| k == key).map(|(_, v)| v) } else { None } }
    fn as_f64(&self) -> Option<f64> { match self { Value::Num(n) => Some(*n), _ => None } }
}
impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Value::Null => write!(f, "null"), Value::Bool(b) => write!(f, "{}", b), Value::Num(n) => write!(f, "{}", n), Value::Str(s) => write!(f, "{:?}", s),
            Value::List(items) => { f.write_str("[")?; for (i, v) in items.iter().enumerate() { if i > 0 { f.write_str(",")?; } write!(f, "{}", v)?; } f.write_str("]") }
            Value::Object(fields) => { write!(f, "{{")?; for (i, (k, v)) in fields.iter().enumerate() { if i > 0 { write!(f, ",")?; } write!(f, "{:?}:{}", k, v)?; } write!(f, "}}") }
        }
    }
}

fn main() {
    let text = "{\"name\": \"graft\", \"tags\": [\"a\", \"b\\\"c\"],\n \"n\": -1.5, \"ok\": true, \"none\": null, \"deep\": {\"x\": [1, 2, [3]]}}";
    let v = Parser::new(text).value().unwrap();
    println!("{}", v);
    println!("{:?}", v.get("n").and_then(|n| n.as_f64()));
    println!("{:?}", v.get("deep").and_then(|d| d.get("x")));
    for bad in ["[1, 2", "{\"a\" 1}", "[1 2]", "tru", "\"abc"] { println!("{:?}", Parser::new(bad).value()); }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    fn walk<'v>(v: &'v Value, counts: &mut HashMap<&'v str, usize>) {
        let kind = match v { Value::Null => "null", Value::Bool(_) => "bool", Value::Num(_) => "num", Value::Str(_) => "str", Value::List(l) => { l.iter().for_each(|x| walk(x, counts)); "list" } Value::Object(o) => { for (_, x) in o { walk(x, counts); } "object" } };
        *counts.entry(kind).or_insert(0) += 1;
    }
    walk(&v, &mut counts);
    let mut c: Vec<_> = counts.into_iter().collect();
    c.sort();
    println!("{:?}", c);
}
