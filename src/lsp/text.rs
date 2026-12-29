//! Positions and names of files as an editor gives them. A position of the protocol is a
//! line and a count of UTF-16 code units; the compiler counts bytes.

use std::path::{Path, PathBuf};

use crate::diag::Pos;

/// Where the lines of a text start.
pub struct Lines(Vec<usize>);

impl Lines {
    pub fn new(text: &str) -> Lines {
        let ends = text.bytes().enumerate().filter(|(_, b)| *b == b'\n');
        Lines(std::iter::once(0).chain(ends.map(|(i, _)| i + 1)).collect())
    }

    /// Line and UTF-16 column, both from 0, of a byte offset.
    pub fn position(&self, text: &str, offset: usize) -> (usize, usize) {
        let offset = floor(text, offset);
        let line = self.0.partition_point(|&s| s <= offset).saturating_sub(1);
        let start = self.0.get(line).copied().unwrap_or(0);
        let before = text.get(start..offset).unwrap_or_default();
        (line, before.chars().map(char::len_utf16).sum())
    }

    /// The byte offset of a position. One past the end of its line is the end of the line.
    pub fn offset(&self, text: &str, line: usize, column: usize) -> usize {
        let Some(&start) = self.0.get(line) else {
            return text.len();
        };
        let rest = text.get(start..).unwrap_or_default();
        let mut units = 0;
        for (i, c) in rest.char_indices() {
            let is_end = c == '\n' || (c == '\r' && rest[i..].starts_with("\r\n"));
            // Half of a pair of units is taken as the character it is part of.
            if is_end || units + c.len_utf16() > column {
                return start + i;
            }
            units += c.len_utf16();
        }
        text.len()
    }

    /// The byte offset of a position of a diagnostic: line and column in characters, from 1.
    pub fn offset_of(&self, text: &str, pos: Pos) -> usize {
        let Some(&start) = self.0.get(pos.line.saturating_sub(1)) else {
            return text.len();
        };
        let rest = text.get(start..).unwrap_or_default();
        let at = rest.char_indices().nth(pos.col.saturating_sub(1));
        at.map_or(text.len(), |(i, _)| start + i)
    }

    /// The JSON of the range between two byte offsets.
    pub fn range(&self, text: &str, start: usize, end: usize) -> String {
        let (a, b) = self.position(text, start);
        let (c, d) = self.position(text, end.max(start));
        range_json((a, b), (c, d))
    }
}

pub fn range_json(start: (usize, usize), end: (usize, usize)) -> String {
    format!(
        "{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}}",
        start.0, start.1, end.0, end.1
    )
}

/// The closest offset at or before `offset` at which a character starts.
pub fn floor(text: &str, offset: usize) -> usize {
    let mut at = offset.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn hex(b: u8) -> Option<u8> {
    char::from(b).to_digit(16).map(|d| d as u8)
}

fn decoded(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let escaped = (b[i] == b'%')
            .then(|| Some(hex(*b.get(i + 1)?)? * 16 + hex(*b.get(i + 2)?)?))
            .flatten();
        match escaped {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The file a `file:` URI names; nothing for one of another kind, such as `untitled:`.
pub fn path_of_uri(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = decoded(rest);
    let path = match rest.strip_prefix('/') {
        // `file:///c:/dir` on Windows, `file:///dir` elsewhere.
        Some(local) if local.as_bytes().get(1) == Some(&b':') => local.to_string(),
        Some(_) => rest.clone(),
        // `file://server/share`
        None => format!("//{rest}"),
    };
    Some(PathBuf::from(match cfg!(windows) {
        true => path.replace('/', "\\"),
        false => path,
    }))
}

pub fn uri_of_path(path: &Path) -> String {
    let text = path.display().to_string().replace('\\', "/");
    let text = text.strip_prefix("//?/").unwrap_or(&text);
    let mut uri = match text.strip_prefix("//") {
        Some(_) => "file:".to_string(),
        None if text.starts_with('/') => "file://".to_string(),
        None => "file:///".to_string(),
    };
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~:".contains(&b) {
            uri.push(char::from(b));
        } else {
            uri.push_str(&format!("%{b:02X}"));
        }
    }
    uri
}

/// What two names of the same file have in common.
pub fn key_of_path(path: &Path) -> String {
    let text = path.display().to_string().replace('\\', "/");
    match cfg!(windows) {
        true => text.to_lowercase(),
        false => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_utf16_units() {
        let text = "a ế 😀 b\r\nx";
        let lines = Lines::new(text);
        let b = text.find('b').unwrap_or(0);
        assert_eq!(lines.position(text, b), (0, 7));
        assert_eq!(lines.offset(text, 0, 7), b);
        // In the middle of the pair, and past the end of the line.
        assert_eq!(lines.offset(text, 0, 5), text.find('😀').unwrap_or(0));
        assert_eq!(lines.offset(text, 0, 99), b + 1);
        assert_eq!(lines.offset(text, 9, 0), text.len());
    }

    #[test]
    fn uris_name_files() {
        let path = path_of_uri("file:///c%3A/a%20b/%E1%BA%BF.gft").expect("a path");
        assert_eq!(key_of_path(&path).to_lowercase(), "c:/a b/ế.gft");
        assert_eq!(path_of_uri("untitled:Untitled-1"), None);
        let uri = uri_of_path(&path);
        assert_eq!(path_of_uri(&uri), Some(path));
    }
}
