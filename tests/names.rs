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
/// `=>` such a word is a new variable for Rust and the variant here, so it gets another name in its
/// arm, and is refused where that name has a meaning already.
#[test]
fn an_own_name_alone_in_an_arm_says_what_to_write() {
    let parse = "fn parse(t: &str) -> Result<i32, String> { t.parse::<i32>().map_err(|e| e.to_string()) }\n";
    let src = format!(
        "{parse}fn main() {{ let again: Result<i32, String> = match parse(\"z\") {{ Ok(v) => Ok(v), err => err }}; println!(\"{{}}\", again.is_err()); }}\n"
    );
    assert_eq!(run(&src).0, "true\n");
    let src = format!(
        "{parse}fn main() {{ let err_value = 1; let again: Result<i32, String> = match parse(\"z\") {{ Ok(v) => Ok(v), err => {{ println!(\"{{}}\", err_value); err }} }}; println!(\"{{:?}}\", again); }}\n"
    );
    let said = refused(&src);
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

/// Whether the fixes of a program's errors are sure ones, with what each says.
fn fixes(src: &str) -> Vec<(bool, String)> {
    let errors = compile(src).err().unwrap_or_default();
    let fixes = errors.into_iter().filter_map(|d| d.fix);
    fixes.map(|f| (f.sure, f.description)).collect()
}

/// A function of Rust that is not there looks like another one of the library, which does
/// something else: `fold` goes the other way round than `rfold`. That is said, and `--fix`
/// leaves the program as it is.
#[test]
fn a_look_alike_of_the_library_is_only_a_guess() {
    let cases = [
        (
            "let v = vec![3, 1, 4]; println!(\"{}\", v.iter().rfold(0, |a, x| a * 2 + x));",
            "fold",
        ),
        (
            "let v = vec![3, 1, 4]; println!(\"{:?}\", v.iter().try_rfold(0, |a, x| Some(a + x)));",
            "try_fold",
        ),
        ("let v = vec![3, 1, 4]; println!(\"{}\", lenth(&v));", "len"),
    ];
    for (body, like) in cases {
        let said = fixes(&format!("fn main() {{ {body} }}\n"));
        let guess = (false, format!("did you mean `{like}`?"));
        assert_eq!(said, [guess], "{body}");
    }
}

/// Whatever else of Rust the library has no function for is never renamed by itself.
#[test]
fn no_unknown_function_of_rust_is_renamed_by_itself() {
    let bodies = [
        "let v = vec![3, 1, 4]; println!(\"{:?}\", v.iter().rposition(|x| *x == 1));",
        "println!(\"{:?}\", \"a b c\".rsplitn(2, ' ').collect::<Vec<_>>());",
        "println!(\"{:?}\", \"a b c\".rsplit_once(' '));",
        "let v = vec![3, 1, 4]; println!(\"{:?}\", v.iter().rfind(|x| **x > 1));",
        "let v = vec![3, 1, 4]; println!(\"{:?}\", v.iter().try_rfold(0, |a, x| Some(a + x)));",
        "let v = vec![3, 1, 4]; println!(\"{:?}\", v.rchunks(2).collect::<Vec<_>>());",
        "println!(\"{:?}\", \"abc\".rmatches('c').collect::<Vec<_>>());",
        "println!(\"{:?}\", \"abc\".trim_start_matches('a').rfind('c'));",
    ];
    for body in bodies {
        let said = fixes(&format!("fn main() {{ {body} }}\n"));
        assert!(said.iter().all(|(sure, _)| !sure), "{body}: {said:?}");
    }
}

/// A slip in a name that the program declares is still put right by itself.
#[test]
fn a_look_alike_of_the_program_is_put_in() {
    let cases = [
        ("fn total_of(v: &Vec<i64>) -> i64 { v.iter().sum() }\nfn main() { println!(\"{}\", totl_of(&vec![1, 2])); }\n", "total_of"),
        ("fn main() { let counter = 3; println!(\"{}\", countr); }\n", "counter"),
        ("struct Point { width: i64, height: i64 }\nfn main() { let p = Point { width: 1, heigth: 2 }; println!(\"{}\", p.width + p.height); }\n", "height"),
        ("struct Point { width: i64, height: i64 }\nfn main() { let p = Point { width: 1, height: 2 }; println!(\"{}\", p.widht + p.height); }\n", "width"),
        ("enum Shape { Circle, Square }\nfn main() { let s = Shape::Circel; if let Shape::Square = s { println!(\"square\"); } }\n", "Circle"),
    ];
    for (src, like) in cases {
        let sure = (true, format!("did you mean `{like}`?"));
        assert_eq!(fixes(src), [sure], "{src}");
    }
}
