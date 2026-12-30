//! The highlighting of the editor extension must agree with the lexer of the compiler about
//! what is a string, a comment, a number and a keyword. It is run with `node` and no
//! packages; without `node` there is nothing to run it with.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use graft::json::{self, Json};
use graft::lexer::{lex, T};

const GRAMMAR: &str = "editors/vscode/syntaxes/graft.tmLanguage.json";

/// Every Graft program the repository has: the library and the programs written as Rust.
fn sources() -> Vec<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    for (folder, extension) in [("src/prelude", "gft"), ("tests/rust", "rs")] {
        for entry in fs::read_dir(root.join(folder)).expect("a folder") {
            let path = entry.expect("an entry").path();
            if path.extension().is_some_and(|x| x == extension) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The scopes at a byte.
fn scopes(spans: &[Json], at: usize) -> &str {
    let number = |s: &Json, i: usize| s.as_arr().and_then(|a| a[i].as_usize()).expect("a number");
    let found = spans.partition_point(|s| number(s, 1) <= at);
    let span = spans.get(found).filter(|s| number(s, 0) <= at);
    span.and_then(|s| s.as_arr()?[2].as_str()).unwrap_or("")
}

#[test]
fn the_grammar_agrees_with_the_lexer() {
    let files = sources();
    assert!(files.len() > 40, "{}", files.len());
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let run = Command::new("node")
        .arg(root.join("editors/vscode/test/tokenize.js"))
        .arg(root.join(GRAMMAR))
        .args(&files)
        .output();
    let run = match run {
        Ok(run) => run,
        Err(e) => {
            eprintln!("node is not there, the grammar is not checked: {e}");
            return;
        }
    };
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let results = json::parse(&String::from_utf8_lossy(&run.stdout)).expect("JSON");
    let results = results.as_arr().expect("a list");
    assert_eq!(results.len(), files.len());
    let mut wrong = Vec::new();
    for (path, result) in files.iter().zip(results) {
        let text = fs::read_to_string(path).expect("a file");
        let spans = result.get("spans").and_then(Json::as_arr).expect("spans");
        let mut say = |at: usize, what: &str| {
            let line = text[..at].matches('\n').count() + 1;
            wrong.push(format!(
                "{}:{line}: {what}: `{}` is `{}`",
                path.display(),
                text.lines().nth(line - 1).unwrap_or(""),
                scopes(spans, at)
            ));
        };
        if result.get("open").and_then(Json::as_usize) != Some(0) {
            say(0, "something is not closed at the end");
        }
        let mut before = 0;
        for token in lex(&text).expect("it lexes") {
            let (start, end) = (token.start as usize, token.end as usize);
            // Between two tokens are only spaces and comments.
            for (i, c) in text[before..start].char_indices() {
                if !c.is_whitespace() && !scopes(spans, before + i).contains("comment") {
                    say(before + i, "a comment");
                    break;
                }
            }
            before = end;
            if start == end {
                continue;
            }
            let found = scopes(spans, start);
            let wanted: &[&str] = match token.t {
                T::Str(_) | T::Plain(_) | T::Bytes(_) | T::Raw(_) => &["string.quoted"],
                T::Char(_) => &["string.quoted.single"],
                // A byte is a number that is written between quotes, as `b'a'`.
                T::Typed(_) if text[start..].starts_with("b'") => &["string.quoted.single"],
                T::Int(_) | T::Float(_) | T::Typed(_) => &["constant.numeric"],
                T::Fn | T::Struct | T::Enum | T::Const | T::Let => &["storage."],
                T::If | T::Else | T::While | T::For | T::In | T::Match | T::Return => {
                    &["keyword.control"]
                }
                T::True | T::False => &["constant.language"],
                _ => &[],
            };
            let is_in_text = found.contains("comment") || found.contains("string");
            let fits = match wanted {
                [] => !is_in_text,
                wanted => wanted.iter().any(|w| found.contains(w)),
            };
            if !fits {
                say(start, "a token");
            }
            let is_string = wanted.first().is_some_and(|w| w.starts_with("string"));
            if is_string && !scopes(spans, end - 1).contains("string") {
                say(end - 1, "the end of a string");
            }
        }
    }
    wrong.truncate(20);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
