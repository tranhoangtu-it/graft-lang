//! What a `let`, a loop or a pattern gives a value to: one variable, the parts of a tuple,
//! or the elements of a list. The tree keeps it as text in one spelling: `a`, `(a, mut b)`,
//! `[a, b]`, and for a loop also `i, x` and `i, (a, b)`.

/// The pieces between the commas that stand in no brackets.
pub(crate) fn split(text: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut open = 0;
    let mut start = 0;
    for (i, b) in text.bytes().enumerate() {
        match b {
            b'(' | b'[' => open += 1,
            b')' | b']' => open -= 1,
            b',' if open == 0 => {
                pieces.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    pieces.push(text[start..].trim());
    pieces
}

/// Whether it names the elements of a list: `[a, b]`.
pub(crate) fn is_list(text: &str) -> bool {
    text.starts_with('[')
}

/// The parts of `(a, b)` or `[a, b]`, `None` for a variable.
pub(crate) fn parts(text: &str) -> Option<Vec<&str>> {
    let inside = text
        .strip_prefix(['(', '['])
        .and_then(|rest| rest.strip_suffix([')', ']']))?;
    // `(a, b), (c, d)` is two of them.
    (split(text).len() == 1).then(|| split(inside))
}

/// The variable without its `mut`, and whether it has one.
pub(crate) fn variable(text: &str) -> (&str, bool) {
    match text.strip_prefix("mut ") {
        Some(name) => (name, true),
        None => (text, false),
    }
}

/// The variables that have a `mut`.
pub(crate) fn changing(text: &str) -> Vec<String> {
    let mut words = text
        .split(['(', ')', '[', ']', ',', ' '])
        .filter(|w| !w.is_empty());
    let mut found = Vec::new();
    while let Some(word) = words.next() {
        if word == "mut" {
            found.extend(words.next().map(str::to_string));
        }
    }
    found
}

/// All variables in it, `_` among them, in order.
pub(crate) fn all(text: &str) -> impl Iterator<Item = &str> {
    text.split(['(', ')', '[', ']', ',', ' '])
        .filter(|w| !w.is_empty() && *w != "mut")
}

/// The text for all variables of the patterns `binds` that have a name: `a` or `(a, b)`.
/// `let` declares these when it takes something apart that may not fit.
pub(crate) fn kept<'t>(binds: impl Iterator<Item = &'t str>) -> String {
    let names: Vec<&str> = binds.flat_map(all).filter(|n| *n != "_").collect();
    match names.as_slice() {
        [one] => (*one).to_string(),
        names => format!("({})", names.join(", ")),
    }
}

/// What a loop gives the position or the key to, if anything, and the element.
pub(crate) fn of_loop(text: &str) -> (Option<&str>, &str) {
    match split(text).as_slice() {
        [first, second] => (Some(first), second),
        _ => (None, text),
    }
}

/// The same with `mut` before the variable `name`.
pub(crate) fn with_mut(text: &str, name: &str) -> String {
    match parts(text) {
        Some(parts) => {
            let parts: Vec<String> = parts.iter().map(|p| with_mut(p, name)).collect();
            match is_list(text) {
                true => format!("[{}]", parts.join(", ")),
                false => format!("({})", parts.join(", ")),
            }
        }
        None if text == name => format!("mut {name}"),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_taken_apart() {
        assert_eq!(parts("a"), None);
        assert_eq!(parts("(a, (b, mut c))"), Some(vec!["a", "(b, mut c)"]));
        assert_eq!(parts("(a, b), (c, d)"), None);
        assert_eq!(parts("[a, (b, c)]"), Some(vec!["a", "(b, c)"]));
        assert_eq!(of_loop("i, [a, b]"), (Some("i"), "[a, b]"));
        assert_eq!(variable("mut a"), ("a", true));
        assert_eq!(all("(a, (_, mut c))").collect::<Vec<_>>(), ["a", "_", "c"]);
        assert_eq!(changing("mut i, (a, (_, mut c))"), ["i", "c"]);
        assert_eq!(kept(["(a, _)"].into_iter()), "a");
        assert_eq!(kept(["(a, _)", "b"].into_iter()), "(a, b)");
        assert_eq!(of_loop("i, (a, b)"), (Some("i"), "(a, b)"));
        assert_eq!(of_loop("(a, b), v"), (Some("(a, b)"), "v"));
        assert_eq!(of_loop("(a, b)"), (None, "(a, b)"));
        assert_eq!(with_mut("(a, (b, c))", "c"), "(a, (b, mut c))");
    }
}
