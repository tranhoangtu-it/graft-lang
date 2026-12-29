#[derive(Debug, Clone, PartialEq)]
enum Json { Null, Bool(bool), Num(f64), Str(String), List(Vec<Json>), Obj(Vec<(String, Json)>) }
impl Json {
    fn render(&self, indent: usize) -> String {
        let pad = "  ".repeat(indent);
        match self {
            Json::Null => "null".into(),
            Json::Bool(b) => b.to_string(),
            Json::Num(n) => format!("{}", n),
            Json::Str(s) => format!("\"{}\"", s.replace('"', "\\\"")),
            Json::List(v) if v.is_empty() => "[]".to_string(),
            Json::List(v) => {
                let items: Vec<String> = v.iter().map(|x| format!("{}  {}", pad, x.render(indent + 1))).collect();
                format!("[\n{}\n{}]", items.join(",\n"), pad)
            }
            Json::Obj(fields) => {
                let mut out = String::from("{\n");
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 { out.push_str(",\n"); }
                    out += &format!("{}  \"{}\": {}", pad, k, v.render(indent + 1));
                }
                out.push('\n');
                out.push_str(&pad);
                out.push('}');
                out
            }
        }
    }
    fn get(&self, key: &str) -> Option<&Json> {
        if let Json::Obj(f) = self { f.iter().find(|(k, _)| k == key).map(|(_, v)| v) } else { None }
    }
}
struct P<'a> { src: &'a [u8], pos: usize }
impl<'a> P<'a> {
    fn new(s: &'a str) -> Self { P { src: s.as_bytes(), pos: 0 } }
    fn ws(&mut self) { while self.pos < self.src.len() && self.src[self.pos].is_ascii_whitespace() { self.pos += 1; } }
    fn parse(&mut self) -> Result<Json, String> {
        self.ws();
        match self.src.get(self.pos) {
            None => Err("eof".into()),
            Some(b'n') => self.word("null", Json::Null),
            Some(b't') => self.word("true", Json::Bool(true)),
            Some(b'f') => self.word("false", Json::Bool(false)),
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b'[') => {
                self.pos += 1;
                let mut v = vec![];
                loop {
                    self.ws();
                    if self.src.get(self.pos) == Some(&b']') { self.pos += 1; return Ok(Json::List(v)); }
                    v.push(self.parse()?);
                    self.ws();
                    match self.src.get(self.pos) { Some(b',') => self.pos += 1, Some(b']') => {}, c => return Err(format!("bad list at {}: {:?}", self.pos, c.map(|&b| b as char))) }
                }
            }
            Some(b'{') => {
                self.pos += 1;
                let mut fields = Vec::new();
                loop {
                    self.ws();
                    if self.src.get(self.pos) == Some(&b'}') { self.pos += 1; break; }
                    let k = self.string()?;
                    self.ws();
                    if self.src.get(self.pos) != Some(&b':') { return Err(format!("expected ':' at {}", self.pos)); }
                    self.pos += 1;
                    fields.push((k, self.parse()?));
                    self.ws();
                    if self.src.get(self.pos) == Some(&b',') { self.pos += 1; }
                }
                Ok(Json::Obj(fields))
            }
            Some(c) if c.is_ascii_digit() || *c == b'-' => {
                let start = self.pos;
                while self.pos < self.src.len() && matches!(self.src[self.pos], b'0'..=b'9' | b'-' | b'.' | b'e') { self.pos += 1; }
                std::str::from_utf8(&self.src[start..self.pos]).unwrap().parse().map(Json::Num).map_err(|e| format!("{}", e))
            }
            Some(&c) => Err(format!("unexpected '{}' at {}", c as char, self.pos)),
        }
    }
    fn word(&mut self, w: &str, v: Json) -> Result<Json, String> {
        if self.src[self.pos..].starts_with(w.as_bytes()) { self.pos += w.len(); Ok(v) } else { Err(format!("expected {}", w)) }
    }
    fn string(&mut self) -> Result<String, String> {
        self.pos += 1;
        let start = self.pos;
        while self.pos < self.src.len() && self.src[self.pos] != b'"' { self.pos += 1; }
        if self.pos >= self.src.len() { return Err("open string".to_string()); }
        let s = String::from_utf8_lossy(&self.src[start..self.pos]).to_string();
        self.pos += 1;
        Ok(s)
    }
}
fn main() {
    let j = P::new(r#"{"a": [1, 2.5, -3e2], "b": {"c": null, "d": true}, "e": "hi", "f": []}"#).parse().unwrap();
    println!("{}", j.render(0));
    println!("{:?}", j.get("a"));
    println!("{:?}", j.get("zz").is_none());
    for bad in ["[1, 2", "{\"a\" 1}", "nul", "[1 2]", "@"] { println!("{:?}", P::new(bad).parse()); }
}
