//! Minimal JSON reader/escaper (zero dependencies). Used for patch input and
//! diagnostic output; not a general-purpose library.

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_usize(&self) -> Option<usize> {
        match self {
            Json::Num(n) if *n >= 0.0 && n.fract() == 0.0 => Some(*n as usize),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }
}

/// Returns `s` as a quoted JSON string literal.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn parse(src: &str) -> Result<Json, String> {
    let mut p = P {
        c: src.chars().collect(),
        i: 0,
        depth: 0,
    };
    let v = p.value()?;
    p.ws();
    if p.i < p.c.len() {
        return Err(format!("trailing characters after JSON value at {}", p.i));
    }
    Ok(v)
}

/// Lists and objects inside of each other. Requests and patches need a handful.
const MAX_DEPTH: usize = 128;

struct P {
    c: Vec<char>,
    i: usize,
    depth: usize,
}

impl P {
    fn ws(&mut self) {
        while self.i < self.c.len() && self.c[self.i].is_whitespace() {
            self.i += 1;
        }
    }

    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }

    fn value(&mut self) -> Result<Json, String> {
        self.ws();
        match self.peek() {
            None => Err("unexpected end of JSON".to_string()),
            Some('{') => self.nested(Self::object),
            Some('[') => self.nested(Self::array),
            Some('"') => Ok(Json::Str(self.string()?)),
            Some('t') => self.lit("true", Json::Bool(true)),
            Some('f') => self.lit("false", Json::Bool(false)),
            Some('n') => self.lit("null", Json::Null),
            Some(ch) if ch == '-' || ch.is_ascii_digit() => self.number(),
            Some(ch) => Err(format!("unexpected `{ch}` in JSON at {}", self.i)),
        }
    }

    fn nested(&mut self, read: fn(&mut P) -> Result<Json, String>) -> Result<Json, String> {
        if self.depth == MAX_DEPTH {
            return Err(format!(
                "JSON nested more than {MAX_DEPTH} deep at {}",
                self.i
            ));
        }
        self.depth += 1;
        let read = read(self);
        self.depth -= 1;
        read
    }

    fn lit(&mut self, word: &str, v: Json) -> Result<Json, String> {
        let end = self.i + word.chars().count();
        let got: String = self
            .c
            .get(self.i..end)
            .map(|s| s.iter().collect())
            .unwrap_or_default();
        if got == word {
            self.i = end;
            Ok(v)
        } else {
            Err(format!("invalid JSON literal at {}", self.i))
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let s = self.i;
        while self.i < self.c.len()
            && matches!(self.c[self.i], '0'..='9' | '-' | '+' | '.' | 'e' | 'E')
        {
            self.i += 1;
        }
        let text: String = self.c[s..self.i].iter().collect();
        text.parse::<f64>()
            .map(Json::Num)
            .map_err(|_| format!("invalid JSON number `{text}`"))
    }

    fn string(&mut self) -> Result<String, String> {
        self.i += 1; // opening quote
        let mut out = String::new();
        loop {
            let Some(ch) = self.peek() else {
                return Err("unterminated JSON string".to_string());
            };
            self.i += 1;
            match ch {
                '"' => return Ok(out),
                '\\' => {
                    let Some(esc) = self.peek() else {
                        return Err("unterminated JSON escape".to_string());
                    };
                    self.i += 1;
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'b' => out.push('\u{8}'),
                        'f' => out.push('\u{c}'),
                        'u' => out.push(self.unicode_escape()?),
                        other => return Err(format!("invalid JSON escape `\\{other}`")),
                    }
                }
                c => out.push(c),
            }
        }
    }

    /// The character after `\\u`. One past U+FFFF is written as two halves.
    fn unicode_escape(&mut self) -> Result<char, String> {
        let first = self.four_digits()?;
        let code = match first {
            0xD800..=0xDBFF => {
                let has_second = self.c.get(self.i..self.i + 2) == Some(&['\\', 'u']);
                if has_second {
                    self.i += 2;
                }
                match has_second.then(|| self.four_digits()).transpose()? {
                    Some(second @ 0xDC00..=0xDFFF) => {
                        0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
                    }
                    _ => first,
                }
            }
            _ => first,
        };
        char::from_u32(code).ok_or_else(|| format!("`\\u{first:04x}` is only half of a character"))
    }

    fn four_digits(&mut self) -> Result<u32, String> {
        let digits = self.c.get(self.i..self.i + 4).unwrap_or_default();
        if digits.len() < 4 || !digits.iter().all(char::is_ascii_hexdigit) {
            return Err("invalid \\u escape: it takes four hexadecimal digits".to_string());
        }
        let hex: String = digits.iter().collect();
        self.i += 4;
        u32::from_str_radix(&hex, 16).map_err(|e| e.to_string())
    }

    fn array(&mut self) -> Result<Json, String> {
        self.i += 1;
        let mut items = Vec::new();
        self.ws();
        if self.peek() == Some(']') {
            self.i += 1;
            return Ok(Json::Arr(items));
        }
        loop {
            items.push(self.value()?);
            self.ws();
            match self.peek() {
                Some(',') => self.i += 1,
                Some(']') => {
                    self.i += 1;
                    return Ok(Json::Arr(items));
                }
                _ => return Err(format!("expected `,` or `]` in JSON array at {}", self.i)),
            }
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        self.i += 1;
        let mut members = Vec::new();
        self.ws();
        if self.peek() == Some('}') {
            self.i += 1;
            return Ok(Json::Obj(members));
        }
        loop {
            self.ws();
            if self.peek() != Some('"') {
                return Err(format!(
                    "expected a string key in JSON object at {}",
                    self.i
                ));
            }
            let key = self.string()?;
            self.ws();
            if self.peek() != Some(':') {
                return Err(format!("expected `:` after JSON key at {}", self.i));
            }
            self.i += 1;
            members.push((key, self.value()?));
            self.ws();
            match self.peek() {
                Some(',') => self.i += 1,
                Some('}') => {
                    self.i += 1;
                    return Ok(Json::Obj(members));
                }
                _ => return Err(format!("expected `,` or `}}` in JSON object at {}", self.i)),
            }
        }
    }
}
