//! Prints the tables of `src/prelude/unicode_more.gft` from what the library of Rust knows about
//! characters. Run it after Rust takes over a new version of Unicode:
//!
//!     rustc tools/unicode_tables.rs -o unicode_tables && ./unicode_tables > tables.txt
//!
//! and put the constants it prints in place of those in the file. `tests/unicode.rs` compares
//! what they say with the library of Rust for every character.

/// Digits of 56, from `#` on: none of them means something inside of a string of Graft.
const BASE: u32 = 56;
/// A place in a table has three digits. Characters from here on are named in the code itself.
const LIMIT: u32 = BASE * BASE * BASE;

fn digits(n: u32) -> String {
    let digit = |d: u32| char::from(b'#' + d as u8);
    [n / (BASE * BASE), n / BASE % BASE, n % BASE]
        .into_iter()
        .map(digit)
        .collect()
}

/// Where runs of characters begin and end for which `is` holds, by turns.
fn table(name: &str, is: impl Fn(char) -> bool) {
    let mut out = String::new();
    let mut inside = false;
    let mut beyond = Vec::new();
    for code in 0..=0x11_0000u32 {
        let now = char::from_u32(code).is_some_and(&is);
        if now != inside {
            match code < LIMIT {
                true => out.push_str(&digits(code)),
                false => beyond.push(format!("{code:#X}")),
            }
            inside = now;
        }
    }
    println!("const {name}: string = \"{out}\";");
    if !beyond.is_empty() {
        println!("// beyond the table: {}", beyond.join(" "));
    }
}

/// The sigma that a capital one becomes in lower case between `before` and `after`.
fn sigma(after: &str) -> char {
    let lower = format!("αΣ{after}").to_lowercase();
    lower.chars().nth(1).unwrap_or(' ')
}

/// What the rule for a sigma at the end of a word skips.
fn is_ignored(c: char) -> bool {
    sigma(&format!("{c}α")) == 'σ' && sigma(&c.to_string()) == 'ς'
}

/// What has a case for that rule, and is not skipped.
fn is_cased(c: char) -> bool {
    sigma(&c.to_string()) == 'σ'
}

fn main() {
    table("__NUMERIC", char::is_numeric);
    table("__UPPERCASE", char::is_uppercase);
    table("__LOWERCASE", char::is_lowercase);
    table("__CASED", is_cased);
    table("__CASE_IGNORED", is_ignored);
    let mut many = String::from("|");
    for c in (0..0x11_0000u32).filter_map(char::from_u32) {
        if c.to_uppercase().count() > 1 {
            many.push(c);
            many.extend(c.to_uppercase());
            many.push('|');
        }
        assert!(c.to_lowercase().count() == 1 || c == 'İ', "{c:?} in lower case");
    }
    println!("const __UPPER_MANY: string = \"{many}\";");
    let spaces: Vec<String> = (0..0x11_0000u32)
        .filter_map(char::from_u32)
        .filter(|c| c.is_whitespace() && !c.is_ascii())
        .map(|c| format!("{:#X}", c as u32))
        .collect();
    println!("// white space beyond ASCII: {}", spaces.join(" "));
}
