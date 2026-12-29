//! The part of TOML that `graft.toml` and `graft.lock` are written in: sections, and
//! `key = value` lines whose value is a string or a table in braces. Everything else is
//! an error that names the line, so nothing is read differently from how it looks.

/// What stands right of a `=`.
#[derive(Debug, PartialEq)]
pub(super) enum Value {
    Text(String),
    Table(Vec<(String, Value)>),
}

/// One `key = value` line.
#[derive(Debug)]
pub(super) struct Entry {
    pub key: String,
    pub value: Value,
    /// From 1.
    pub line: usize,
}

/// A `[name]` or `[[name]]` with the lines below it.
#[derive(Debug)]
pub(super) struct Section {
    pub name: String,
    pub is_list: bool,
    pub line: usize,
    pub entries: Vec<Entry>,
}

/// An error with the line it is in.
pub(super) type Wrong = (usize, String);

struct Line<'a> {
    rest: &'a str,
}

impl Line<'_> {
    fn skip_spaces(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t']);
    }

    fn eat(&mut self, c: char) -> bool {
        self.skip_spaces();
        let found = self.rest.strip_prefix(c);
        self.rest = found.unwrap_or(self.rest);
        found.is_some()
    }

    fn at_end(&mut self) -> bool {
        self.skip_spaces();
        self.rest.is_empty() || self.rest.starts_with('#')
    }

    fn key(&mut self) -> Result<String, String> {
        self.skip_spaces();
        if self.rest.starts_with(['"', '\'']) {
            return self.text();
        }
        let is_key = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
        let len = self.rest.find(|c| !is_key(c)).unwrap_or(self.rest.len());
        if len == 0 {
            return Err(format!("a name is expected, not `{}`", self.rest));
        }
        let (key, rest) = self.rest.split_at(len);
        self.rest = rest;
        Ok(key.to_string())
    }

    /// `"..."` with `\\` and `\"`, or `'...'` as it is.
    fn text(&mut self) -> Result<String, String> {
        self.skip_spaces();
        let mut chars = self.rest.char_indices();
        let quote = match chars.next() {
            Some((_, c @ ('"' | '\''))) => c,
            _ => {
                return Err(format!(
                    "a string in quotes is expected, not `{}`",
                    self.rest
                ))
            }
        };
        let mut out = String::new();
        while let Some((at, c)) = chars.next() {
            if c == quote {
                self.rest = &self.rest[at + 1..];
                return Ok(out);
            }
            if c != '\\' || quote == '\'' {
                out.push(c);
                continue;
            }
            match chars.next().map(|(_, c)| c) {
                Some(c @ ('\\' | '"')) => out.push(c),
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                _ => {
                    return Err(
                        "`\\` stands before `\\`, `\"`, `n` or `t`; write a Windows path in '...'"
                            .to_string(),
                    )
                }
            }
        }
        Err(format!("a string is not closed with {quote}"))
    }

    fn value(&mut self, inside: bool) -> Result<Value, String> {
        if !self.eat('{') {
            return self.text().map(Value::Text);
        }
        if inside {
            return Err("a table cannot stand inside of another".to_string());
        }
        let mut entries: Vec<(String, Value)> = Vec::new();
        while !self.eat('}') {
            let key = self.key()?;
            if !self.eat('=') {
                return Err(format!("`=` is expected after `{key}`"));
            }
            if entries.iter().any(|(k, _)| *k == key) {
                return Err(format!("`{key}` stands twice"));
            }
            let value = self.value(true)?;
            entries.push((key, value));
            if !self.eat(',') {
                if self.eat('}') {
                    break;
                }
                return Err("`,` or `}` is expected; a table stands on one line".to_string());
            }
        }
        Ok(Value::Table(entries))
    }
}

pub(super) fn parse(text: &str) -> Result<Vec<Section>, Wrong> {
    let mut sections: Vec<Section> = Vec::new();
    for (i, text) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let number = i + 1;
        let wrong = |what: String| (number, what);
        let mut line = Line { rest: text };
        if line.at_end() {
            continue;
        }
        if line.eat('[') {
            let is_list = line.eat('[');
            let name = line.key().map_err(wrong)?;
            let closed = line.eat(']') && (!is_list || line.eat(']'));
            if !closed || !line.at_end() {
                return Err(wrong(format!(
                    "a section is written `[{name}]`; a dependency is a line `name = {{ .. }}` under `[dependencies]`"
                )));
            }
            if !is_list && sections.iter().any(|s| s.name == name) {
                return Err(wrong(format!("`[{name}]` stands twice")));
            }
            sections.push(Section {
                name,
                is_list,
                line: number,
                entries: Vec::new(),
            });
            continue;
        }
        let key = line.key().map_err(wrong)?;
        if !line.eat('=') {
            return Err(wrong(format!("`=` is expected after `{key}`")));
        }
        let value = line.value(false).map_err(wrong)?;
        if !line.at_end() {
            return Err(wrong(format!("`{}` is too much on this line", line.rest)));
        }
        let Some(section) = sections.last_mut() else {
            return Err(wrong(format!("`{key}` stands before the first `[..]`")));
        };
        if section.entries.iter().any(|e| e.key == key) {
            return Err(wrong(format!("`{key}` stands twice")));
        }
        section.entries.push(Entry {
            key,
            value,
            line: number,
        });
    }
    Ok(sections)
}

/// `text` as a string of TOML.
pub(super) fn quoted(text: &str) -> String {
    let inside = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\t', "\\t");
    format!("\"{inside}\"")
}

#[cfg(test)]
mod tests {
    use super::{parse, quoted, Value};

    #[test]
    fn sections_strings_and_tables() {
        let text = "# c\n[package]\nname = \"a\" # c\n[dependencies]\nb = { path = 'C:\\x', }\n";
        let sections = parse(text).expect("parses");
        assert_eq!(sections.len(), 2);
        let b = &sections[1].entries[0];
        assert_eq!(b.line, 5);
        let path = Value::Text("C:\\x".to_string());
        assert_eq!(b.value, Value::Table(vec![("path".to_string(), path)]));
        let back = parse(&format!("[a]\nk = {}", quoted("a\\\"b\n"))).expect("parses");
        assert_eq!(
            back[0].entries[0].value,
            Value::Text("a\\\"b\n".to_string())
        );
    }

    #[test]
    fn what_is_wrong_names_its_line() {
        for (text, line) in [
            ("[a]\nk = 1", 2),
            ("k = \"v\"", 1),
            ("[a]\nk = \"v", 2),
            ("[a]\n[a]", 2),
            ("[a]\nk = \"v\" x", 2),
            ("[a]\nk = { a = { } }", 2),
            ("[a]\nk = { a = \"\"", 2),
            ("[a.b]", 1),
        ] {
            assert_eq!(parse(text).expect_err(text).0, line, "{text}");
        }
    }
}
