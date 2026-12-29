//! Names of a program that the language or its library has a use for too.

mod common;

use common::{compile, run};

/// The messages of the errors a program is refused with.
fn refused(src: &str) -> Vec<String> {
    let errors = compile(src).err().unwrap_or_default();
    errors
        .iter()
        .map(|d| format!("{} {}", d.code, d.message))
        .collect()
}

/// A file that writes `Some` and `Err` as Rust does has the small words for itself. Alone before
/// `=>` such a word would be a new variable for Rust and the variant here, so it is refused.
#[test]
fn an_own_name_alone_in_an_arm_says_what_to_write() {
    let src = "fn parse(t: &str) -> Result<i32, String> { t.parse::<i32>().map_err(|e| e.to_string()) }\n\
        fn main() { let again: Result<i32, String> = match parse(\"z\") { Ok(v) => Ok(v), err => err }; println!(\"{:?}\", again); }\n";
    let said = refused(src);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("E0009 `err` alone before `=>`"),
        "{said:?}"
    );
    assert!(said[0].contains("other => .."), "{said:?}");
}

/// Written the way of this language, the small words are the variants, also beside a variable
/// of the same name, and `ok` alone fits a result that holds nothing.
#[test]
fn small_words_stay_variants_in_a_file_without_capital_ones() {
    let src = "fn check(n: i64) -> result<i64, string> { let ok = n > 0; if ok { ok(n) } else { err(\"bad\") } }\n\
        fn unit(n: i64) -> result<unit, string> { if n > 0 { ok() } else { err(\"no\") } }\n\
        fn main() {\n\
            let none = 3;\n\
            print(check(1), check(-1), none);\n\
            match some(unit(1)) { some(ok) => print(\"fine\"), some(err(e)) => print(e), none => print(\"none\") }\n\
            match some(unit(0)) { some(ok) => print(\"fine\"), some(err(e)) => print(e), none => print(\"none\") }\n\
        }\n";
    assert_eq!(run(src).0, "Ok(1) Err(\"bad\") 3\nfine\nno\n");
}

/// The whole names of the variants say the same in any file, so the text that `graft fmt` gives
/// for a program of Rust means what the program meant.
#[test]
fn whole_names_are_the_variants_beside_variables_of_the_small_ones() {
    let src = "fn half(n: i64) -> result<i64, string> { if n % 2 == 0 { result::ok(n / 2) } else { result::err(\"{n} is odd\") } }\n\
        fn main() {\n\
            let none = 7;\n\
            let ok = |x: i64| x + 1;\n\
            let x: option<i64> = option::none;\n\
            print(\"{x:?} {none} {result::ok::<i64, string>(ok(1)):?}\");\n\
            match half(5) { result::ok(ok) => print(ok), result::err(err) => print(\"error: {err}\") }\n\
            if let option::some(some) = option::some(none) { print(some); }\n\
        }\n";
    assert_eq!(run(src).0, "None 7 Ok(2)\nerror: 5 is odd\n7\n");
}
