//! JSON: random values survive being written and read, and texts that are none are
//! refused with the place that is wrong.

mod common;

use graft::link::Os;
use graft::runner::Input;

/// Reads a text from every line, and writes its value or what is wrong with it.
const ECHO: &str = r#"fn main() {
    while let some(line) = read_line() {
        match parse_json(line) {
            ok(v) => {
                let pretty = v.pretty();
                let again = parse_json(pretty).unwrap();
                if again != v { print("differs after pretty"); }
                print(v);
            }
            err(why) => print("error: {why}"),
        }
    }
    let before = heap_live();
    for i in 0..100 {
        assert(parse_json("[\{\"a\":\"b\"},1,\"\\n\",").is_err());
        assert(parse_json("\{\"k\":[1.5,null],\"k\":2}").is_ok());
    }
    assert_eq(heap_live(), before);
}
"#;

/// Numbers that look like chance and are the same in every run.
struct Chance(u64);

impl Chance {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn blank(c: &mut Chance, out: &mut String) {
    for _ in 0..c.below(8).saturating_sub(6) {
        out.push(if c.below(2) == 0 { ' ' } else { '\t' });
    }
}

/// A string as some writer might put it, and as Graft writes it.
fn string(c: &mut Chance, text: &mut String, canon: &mut String) {
    const CHARS: [char; 14] = [
        'a',
        ' ',
        '"',
        '\\',
        '/',
        '\n',
        '\t',
        '\r',
        '\u{8}',
        '\u{c}',
        '\u{1}',
        '\u{7f}',
        'é',
        '\u{1F600}',
    ];
    text.push('"');
    canon.push('"');
    for _ in 0..c.below(12) {
        let ch = CHARS[c.below(CHARS.len() as u64) as usize];
        let short = match ch {
            '"' => Some("\\\""),
            '\\' => Some("\\\\"),
            '\n' => Some("\\n"),
            '\t' => Some("\\t"),
            '\r' => Some("\\r"),
            '\u{8}' => Some("\\b"),
            '\u{c}' => Some("\\f"),
            _ => None,
        };
        match short {
            Some(s) => canon.push_str(s),
            None if (ch as u32) < 32 => canon.push_str(&format!("\\u{:04x}", ch as u32)),
            None => canon.push(ch),
        }
        if c.below(4) == 0 {
            let mut units = [0; 2];
            for unit in ch.encode_utf16(&mut units) {
                text.push_str(&format!("\\u{unit:04X}"));
            }
        } else {
            match short {
                Some(s) => text.push_str(s),
                None if (ch as u32) < 32 => text.push_str(&format!("\\u{:04x}", ch as u32)),
                None => text.push(ch),
            }
        }
    }
    text.push('"');
    canon.push('"');
}

fn number(c: &mut Chance, text: &mut String, canon: &mut String) {
    let written = match c.below(6) {
        0 => (c.next() as i64).to_string(),
        1 => [i64::MIN, i64::MAX, 0, -1][c.below(4) as usize].to_string(),
        2 => (c.next() | 1 << 63).to_string(),
        3 => (c.below(2000) as i64 - 1000).to_string(),
        4 => format!("{:?}", (c.below(4000) as f64 - 2000.0) / 8.0),
        _ => {
            let x = f64::from_bits(c.next());
            format!("{:?}", if x.is_finite() { x } else { -0.0 })
        }
    };
    text.push_str(&written);
    canon.push_str(&written);
}

fn value(c: &mut Chance, depth: u32, text: &mut String, canon: &mut String) {
    blank(c, text);
    match c.below(if depth > 4 { 5 } else { 7 }) {
        0 => both(["null", "true", "false"][c.below(3) as usize], text, canon),
        1 | 2 => number(c, text, canon),
        3 | 4 => string(c, text, canon),
        5 => {
            both("[", text, canon);
            for i in 0..c.below(5) {
                if i > 0 {
                    both(",", text, canon);
                }
                value(c, depth + 1, text, canon);
            }
            blank(c, text);
            both("]", text, canon);
        }
        _ => {
            both("{", text, canon);
            for i in 0..c.below(5) {
                if i > 0 {
                    both(",", text, canon);
                }
                blank(c, text);
                // Keys differ, so that all of them stay.
                let key = format!("\"k{i}\"");
                both(&key, text, canon);
                blank(c, text);
                both(":", text, canon);
                value(c, depth + 1, text, canon);
            }
            blank(c, text);
            both("}", text, canon);
        }
    }
    blank(c, text);
}

fn both(piece: &str, text: &mut String, canon: &mut String) {
    text.push_str(piece);
    canon.push_str(piece);
}

/// Texts with what `serde_json` also refuses, and how the error starts.
const WRONG: &[(&str, &str)] = &[
    ("", "EOF while parsing a value"),
    ("[", "EOF while parsing a value"),
    ("[1", "EOF while parsing a list"),
    ("[1,]", "trailing comma"),
    ("[1 2]", "expected `,` or `]`"),
    ("{", "EOF while parsing an object"),
    ("{\"a\"}", "expected `:`"),
    ("{\"a\":1,}", "trailing comma"),
    ("{a:1}", "key must be a string"),
    ("{\"a\":1 \"b\":2}", "expected `,` or `}`"),
    ("'a'", "expected value"),
    ("tru", "EOF while parsing a value"),
    ("nul1", "expected ident"),
    ("\"abc", "EOF while parsing a string"),
    ("\"\\x\"", "invalid escape"),
    ("\"\\u12\"", "invalid escape"),
    ("\"\\ud800\"", "unexpected end of hex escape"),
    ("\"\\udc00\"", "lone leading surrogate"),
    ("\"\\ud800\\u0041\"", "lone leading surrogate"),
    ("\"\u{1}\"", "control character"),
    ("01", "invalid number"),
    ("-", "invalid number"),
    ("1.", "invalid number"),
    (".5", "expected value"),
    ("1e", "invalid number"),
    ("+1", "expected value"),
    ("NaN", "expected value"),
    ("1e400", "number out of range"),
    ("-1e400", "number out of range"),
    ("[] []", "trailing characters"),
    ("// no", "expected value"),
];

fn input() -> (String, Vec<String>) {
    let mut lines = String::new();
    let mut wanted = Vec::new();
    let mut c = Chance(0x9E37_79B9_7F4A_7C15);
    for _ in 0..3000 {
        let (mut text, mut canon) = (String::new(), String::new());
        value(&mut c, 0, &mut text, &mut canon);
        lines.push_str(&text);
        lines.push('\n');
        wanted.push(canon);
    }
    // As deep as it may be, one deeper, and far too deep.
    for (depth, is_fine) in [(127, true), (128, false), (200_000, false)] {
        let text = "[".repeat(depth) + &"]".repeat(depth);
        lines.push_str(&text);
        lines.push('\n');
        wanted.push(match is_fine {
            true => text,
            false => "error: recursion limit exceeded".to_string(),
        });
    }
    for (text, why) in WRONG {
        lines.push_str(text);
        lines.push('\n');
        wanted.push(format!("error: {why}"));
    }
    (lines, wanted)
}

fn check(out: &str, wanted: &[String], lines: &str) {
    let got: Vec<&str> = out.lines().collect();
    for (i, (want, line)) in wanted.iter().zip(lines.lines()).enumerate() {
        let got = got.get(i).copied().unwrap_or("nothing");
        let fits = match want.starts_with("error: ") {
            true => got.starts_with(want.as_str()) && got.contains(" at line 1 column "),
            false => got == want,
        };
        assert!(fits, "line {i} `{line}` gave `{got}`, not `{want}`");
    }
    assert_eq!(got.len(), wanted.len());
}

#[test]
fn random_values_are_read_and_written_and_wrong_texts_refused_on_windows() {
    if !cfg!(windows) {
        return;
    }
    let (lines, wanted) = input();
    let dir = common::scratch_dir("json");
    for release in [false, true] {
        let image = match release {
            true => common::compile_release_for(Os::Windows, ECHO),
            false => common::compile_for(Os::Windows, ECHO),
        };
        let exe = dir.join(format!("echo-{release}.exe"));
        std::fs::write(&exe, image.expect("it compiles")).expect("write the program");
        let ran = common::run_exe(
            &exe,
            &Input {
                stdin: lines.clone(),
                ..Input::default()
            },
        );
        assert_eq!((ran.code, ran.err.as_str()), (0, ""));
        check(&ran.out, &wanted, &lines);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn random_values_are_read_and_written_and_wrong_texts_refused_on_linux() {
    if !common::linux::available() {
        eprintln!("skipped: no Linux shell");
        return;
    }
    let (lines, wanted) = input();
    let image = common::compile_for(Os::Linux, ECHO).expect("it compiles");
    let job = common::linux::Job {
        image,
        stdin: lines.clone(),
    };
    let ran = common::linux::run_jobs(&[job], None).remove(0);
    assert_eq!((ran.code, ran.err.as_str()), (0, ""));
    check(&ran.out, &wanted, &lines);
}

#[test]
fn plain_values_go_into_a_json_value() {
    let folder = common::scratch_dir("json-plain");
    let file = folder.join("main.gft");
    let text = r#"fn main() {
    let mut v = parse_json("{\"name\": \"x\"}").unwrap();
    let name = "Ann".to_string();
    v["a"] = 1;
    v["b"] = 1.5;
    v["c"] = true;
    v["d"] = "text";
    v["e"] = name;
    if v["name"] == "x" { println!("same"); }
    println!("{v} {name}");
}
"#;
    std::fs::write(&file, text).expect("a file");
    let ran = std::process::Command::new(env!("CARGO_BIN_EXE_graft"))
        .arg("run")
        .arg(&file)
        .output()
        .expect("graft runs");
    let _ = std::fs::remove_dir_all(&folder);
    let said = String::from_utf8_lossy(&ran.stdout).replace("\r\n", "\n");
    let want =
        "same\n{\"name\":\"x\",\"a\":1,\"b\":1.5,\"c\":true,\"d\":\"text\",\"e\":\"Ann\"} Ann\n";
    assert_eq!(said, want, "{}", String::from_utf8_lossy(&ran.stderr));
}
