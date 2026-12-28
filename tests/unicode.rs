//! The letters of all scripts and their cases: what the tables of the library say,
//! compared with the library of Rust for every character that can be one.

mod common;

const PROGRAM: &str = "\
fn main() uses io {
    for code in 0..0x32000 {
        if code >= 0xD800 && code < 0xE000 { continue; }
        let mut s: string = \"\";
        s.push_char(code);
        print(\"{} {} {}\", is_letter(s), s.to_lower().codes()[0], s.to_upper().codes()[0]);
    }
}
";

/// Letters both have to know. Unicode gets new ones every year, so the tables and the
/// version of Rust that runs this may each know some that the other does not.
const LEAST_KNOWN: usize = 100_000;
const LEAST_CASED: usize = 2_500;

fn only(mut other: impl Iterator<Item = char>, c: char) -> char {
    match (other.next(), other.next()) {
        (Some(new), None) => new,
        _ => c,
    }
}

#[test]
fn letters_and_their_cases_are_those_of_unicode() {
    for ran in common::run_everywhere("unicode", PROGRAM, "") {
        assert_eq!((ran.err.as_str(), ran.code), ("", 0));
        let mut lines = ran.out.lines();
        let (mut known, mut cased) = (0, 0);
        for c in (0..0x32000).filter_map(char::from_u32) {
            let said = lines.next().expect("a line for every character");
            let (lower, upper) = (only(c.to_lowercase(), c), only(c.to_uppercase(), c));
            let want = [
                c.is_alphabetic().to_string(),
                (lower as u32).to_string(),
                (upper as u32).to_string(),
            ];
            let unknown = ["false".to_string(), (c as u32).to_string()];
            for (said, want) in said.split(' ').zip(&want) {
                let is_unknown = |what: &str| unknown.iter().any(|u| u == what);
                assert!(
                    said == want || is_unknown(said) || is_unknown(want),
                    "{c:?}: {said}"
                );
            }
            if said == want.join(" ") {
                known += usize::from(c.is_alphabetic());
                cased += usize::from(lower != c || upper != c);
            }
        }
        assert!(known > LEAST_KNOWN, "only {known} letters are the same");
        assert!(cased > LEAST_CASED, "only {cased} have the same cases");
        assert_eq!(lines.next(), None);
    }
}
