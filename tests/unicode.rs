//! What the library knows about characters: letters, cases, numbers and white space, compared
//! with the library of Rust for every character that can be one. The tables come from
//! `tools/unicode_tables.rs`.

mod common;

const PROGRAM: &str = "\
fn show(s: &string) -> string {
    s.codes().map(|c| c.to_string()).join(\"+\")
}

fn main() uses io {
    for code in 0..0x32000 {
        if code >= 0xD800 && code < 0xE000 { continue; }
        let mut s: string = \"\";
        s.push_char(code);
        let c = to_char(code);
        let classes = to_i64(is_numeric(c)) + 2 * to_i64(is_uppercase(c)) + 4 * to_i64(is_lowercase(c))
            + 8 * to_i64(is_whitespace(c)) + 16 * to_i64(is_alphanumeric(c)) + 32 * to_i64(is_control(c));
        let after = (\"αΣ\" + s).to_lower().codes()[1];
        let between = (\"αΣ\" + s + \"α\").to_lower().codes()[1];
        print(\"{} {} {} {} {} {}\", is_letter(s), show(s.to_lower()), show(s.to_upper()), classes, after, between);
    }
}
";

/// Letters both have to know. Unicode gets new ones every year, so the tables and the
/// version of Rust that runs this may each know some that the other does not.
const LEAST_KNOWN: usize = 100_000;
const LEAST_CASED: usize = 2_500;
/// Up to here nothing has changed for a long time, so everything has to be the same.
const SETTLED: u32 = 0x530;
fn show(text: &str) -> String {
    let codes: Vec<String> = text.chars().map(|c| (c as u32).to_string()).collect();
    codes.join("+")
}

/// The sigma that the capital one in `text` becomes in lower case.
fn sigma(text: String) -> String {
    let lower = text.to_lowercase();
    lower.chars().nth(1).map_or(0, |c| c as u32).to_string()
}

#[test]
fn characters_are_what_they_are_in_unicode() {
    for ran in common::run_everywhere("unicode", PROGRAM, "") {
        assert_eq!((ran.err.as_str(), ran.code), ("", 0));
        let mut lines = ran.out.lines();
        let (mut known, mut cased, mut classed) = (0, 0, 0);
        for c in (0..0x32000).filter_map(char::from_u32) {
            let said = lines.next().expect("a line for every character");
            let own = c.to_string();
            let (lower, upper) = (own.to_lowercase(), own.to_uppercase());
            let classes = [
                c.is_numeric(),
                c.is_uppercase(),
                c.is_lowercase(),
                c.is_whitespace(),
                c.is_alphanumeric(),
                c.is_control(),
            ];
            let classes: u32 = classes
                .iter()
                .enumerate()
                .map(|(i, is)| u32::from(*is) << i)
                .sum();
            let want = [
                c.is_alphabetic().to_string(),
                show(&lower),
                show(&upper),
                classes.to_string(),
                sigma(format!("αΣ{c}")),
                sigma(format!("αΣ{c}α")),
            ];
            let said: Vec<&str> = said.split(' ').collect();
            assert_eq!(said.len(), want.len(), "{c:?}");
            let unknown = ["false".to_string(), (c as u32).to_string()];
            for (said, want) in said.iter().zip(&want).take(3) {
                let is_unknown = |what: &str| unknown.iter().any(|u| u == what);
                assert!(
                    said == want || is_unknown(said) || is_unknown(want),
                    "{c:?}: {said}, not {want}"
                );
            }
            // A character that one of the two does not know yet is of no class there.
            if said[3..] != want[3..] {
                let is_new = c as u32 >= SETTLED && (said[3] == "0" || want[3] == "0");
                assert!(is_new, "{c:?}: {said:?}, not {want:?}");
            } else {
                classed += usize::from(want[3] != "0");
            }
            if said[..3] == want[..3] {
                known += usize::from(c.is_alphabetic());
                cased += usize::from(lower != own || upper != own);
            }
        }
        assert!(known > LEAST_KNOWN, "only {known} letters are the same");
        assert!(cased > LEAST_CASED, "only {cased} have the same cases");
        assert!(
            classed > LEAST_KNOWN,
            "only {classed} are of the same class"
        );
        assert_eq!(lines.next(), None);
    }
}

/// A text as a literal of Graft, every character by its number.
fn literal(text: &str) -> String {
    let codes: String = text
        .chars()
        .map(|c| format!("\\u{{{:x}}}", c as u32))
        .collect();
    format!("\"{codes}\"")
}

#[test]
fn texts_are_trimmed_split_and_cased_as_in_rust() {
    let texts = [
        "",
        "  ",
        " a b ",
        "\u{a0} x\u{3000}",
        "a\u{b}b\u{a0}c\u{2003}d\te\u{85}f\u{c}g",
        "\u{2028}line\u{2029}",
        "\u{1680}og\u{205f}ham\u{202f}",
        "ΟΔΟΣ ΟΣ. Σ ΑΣ'Σ ΣΑΣ",
        "Σ",
        "ΑΣ",
        "ΑΣ\u{301}",
        "Α.Σ.Α",
        "ﬁn ǆ ŉ ß İ ΐ",
        "Đà Nẵng MixedCase ÀÉ",
        "tab\there\u{b}",
        "é\u{200b}x",
    ];
    let mut program = String::from(
        "fn show(s: &string) -> string {\n    s.codes().map(|c| c.to_string()).join(\"+\")\n}\n\n\
         fn all(parts: &[string]) -> string {\n    parts.map(|p| show(p)).join(\",\")\n}\n\n\
         fn main() uses io {\n",
    );
    for text in texts {
        program.push_str(&format!(
            "    let t = {};\n    print(\"{{}}|{{}}|{{}}|{{}}|{{}}\", show(t.trim()), show(t.trim_start()), show(t.trim_end()), all(t.words()), all(t.split_ascii_whitespace()));\n    \
             print(\"{{}}|{{}}|{{}}|{{}}|{{}}\", show(t.to_lower()), show(t.to_upper()), show(t.to_ascii_lowercase()), show(t.to_ascii_uppercase()), t.is_ascii());\n",
            literal(text)
        ));
    }
    program.push_str("}\n");
    let all = |parts: Vec<&str>| parts.iter().map(|p| show(p)).collect::<Vec<_>>().join(",");
    let mut want = String::new();
    for t in texts {
        want.push_str(&format!(
            "{}|{}|{}|{}|{}\n",
            show(t.trim()),
            show(t.trim_start()),
            show(t.trim_end()),
            all(t.split_whitespace().collect()),
            all(t.split_ascii_whitespace().collect())
        ));
        want.push_str(&format!(
            "{}|{}|{}|{}|{}\n",
            show(&t.to_lowercase()),
            show(&t.to_uppercase()),
            show(&t.to_ascii_lowercase()),
            show(&t.to_ascii_uppercase()),
            t.is_ascii()
        ));
    }
    for ran in common::run_everywhere("unicode-texts", &program, "") {
        assert_eq!((ran.err.as_str(), ran.code), ("", 0));
        for (i, (got, want)) in ran.out.lines().zip(want.lines()).enumerate() {
            assert_eq!(got, want, "{:?}, line {}", texts[i / 2], i % 2);
        }
        assert_eq!(ran.out.lines().count(), want.lines().count());
    }
}
