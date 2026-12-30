//! Functions of a program in Rust that bear the name of one that is always there here: `print`,
//! `format`, `ok`. In Rust `println!` and `Ok` are no functions of such a name, so there is no
//! question what `print(x)` calls. Here it gets another name where the file is read, `print_`,
//! in its declaration and wherever the file means it. A file that calls no macro is not
//! Rust, and says `print` when it means the one of the library.

use std::collections::HashSet;

use crate::defs::{can_be_own, is_builtin};
use crate::lexer::{Token, T};

fn word(t: Option<&Token>) -> Option<&str> {
    match t.map(|t| &t.t) {
        Some(T::Ident(w)) => Some(w),
        _ => None,
    }
}

/// Whether `len` or `to_string` is for a type of the program, which can have its own one under
/// that name. `at` is where its parameters start.
fn is_for_own_type(toks: &[Token], at: usize) -> bool {
    let rest = toks[at..].iter().take_while(|t| t.t != T::LBrace);
    // `(name: &shapes::Stack<T>`
    let first = rest.skip_while(|t| t.t != T::Colon).skip(1);
    let ends = |t: &&Token| matches!(t.t, T::Comma | T::RParen | T::Lt | T::LBracket);
    let mut names = first.take_while(|t| !ends(t));
    names.any(|t| {
        let name = word(Some(t));
        let declares =
            |w: &[Token]| matches!(w[0].t, T::Struct | T::Enum) && word(w.get(1)) == name;
        name.is_some() && toks.windows(2).any(declares)
    })
}

/// Whether the `{` at `at` opens a module: `mod name {`.
fn opens_module(toks: &[Token], at: usize) -> bool {
    let before = at.checked_sub(2).and_then(|i| toks.get(i));
    word(before) == Some("mod") && word(toks.get(at - 1)).is_some()
}

/// The functions that stand in no `impl` and no `trait` and have such a name. What is in a module
/// inside of the file counts as well.
fn declared(toks: &[Token]) -> HashSet<String> {
    let mut found = HashSet::new();
    let (mut open, mut of_type, mut in_type) = (0, false, false);
    let mut braces = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        match &t.t {
            T::LBrace => {
                let is_module = opens_module(toks, i);
                braces.push(is_module);
                open += i32::from(!is_module);
                in_type |= !is_module && std::mem::take(&mut of_type) && open == 1;
            }
            T::RBrace => {
                open -= i32::from(braces.pop() == Some(false));
                in_type &= open > 0;
            }
            T::Ident(w) if open == 0 && matches!(w.as_str(), "impl" | "trait") => of_type = true,
            T::Fn if !in_type => {
                let name = word(toks.get(i + 1)).filter(|w| is_builtin(w));
                let name = name.filter(|w| !can_be_own(w) || !is_for_own_type(toks, i + 2));
                found.extend(name.map(str::to_string));
            }
            _ => {}
        }
    }
    found
}

/// What a file does with a name that is not called there and stands before no `!`.
#[derive(Default)]
struct Uses {
    /// A variable, a field or a parameter is called so as well.
    is_bound: bool,
    /// It may be one that holds a function, so nothing says what a call means.
    can_be_called: bool,
}

fn uses_of(toks: &[Token], name: &str) -> Uses {
    let mut uses = Uses::default();
    for (i, t) in toks.iter().enumerate() {
        match &t.t {
            T::Str(text) => uses.is_bound |= text.contains(&format!("{{{name}")),
            T::Ident(w) if w == name || w.starts_with(name) && w[name.len()..].starts_with('.') => {
                let before = i.checked_sub(1).map(|at| &toks[at].t);
                let after = toks.get(i + 1).map(|t| &t.t);
                if matches!(before, Some(T::Fn | T::Dot))
                    || matches!(after, Some(T::LParen | T::Bang))
                {
                    continue;
                }
                let is_new = matches!(before, Some(T::Let | T::Mut | T::For | T::Pipe | T::Amp));
                let is_named = matches!(after, Some(T::Colon | T::Assign)) || w != name;
                uses.is_bound |= is_new || is_named;
                // `let print = |x| ..`, `print: fn(i32)`
                let value = toks[i + 1..].iter().take(4);
                let holds = |t: &Token| match &t.t {
                    T::Pipe | T::OrOr | T::Fn => true,
                    T::Ident(w) => matches!(w.as_str(), "impl" | "dyn" | "Fn" | "Box" | "move"),
                    _ => false,
                };
                uses.can_be_called |= (is_new || is_named) && value.into_iter().any(holds);
            }
            _ => {}
        }
    }
    uses
}

/// Whether the file calls a macro, as every program in Rust that prints does.
pub(super) fn is_rust(toks: &[Token]) -> bool {
    toks.windows(3).any(|w| {
        matches!(w[0].t, T::Ident(_))
            && w[1].t == T::Bang
            && matches!(w[2].t, T::LParen | T::LBracket | T::LBrace)
    })
}

/// What a name becomes when the function `name` is called `other`: itself, or the end of a path
/// through `modules` of the file. `None` if it means something else.
fn renamed(known: &str, name: &str, other: &str, modules: &HashSet<&str>) -> Option<String> {
    let path = match known.strip_suffix(name)? {
        "" => return Some(other.to_string()),
        path => path.strip_suffix("::")?,
    };
    let is_module =
        |part: &str| matches!(part, "self" | "super" | "crate") || modules.contains(part);
    path.split("::")
        .all(is_module)
        .then(|| format!("{path}::{other}"))
}

/// Gives these functions their other names.
pub(super) fn rename(toks: &mut [Token]) {
    let named = |w: &[Token]| w[0].t == T::Fn && word(w.get(1)).is_some_and(is_builtin);
    if !toks.windows(2).any(named) || !is_rust(toks) {
        return;
    }
    let modules: Vec<Token> = toks
        .windows(2)
        .filter(|w| word(w.first()) == Some("mod"))
        .map(|w| w[1].clone())
        .collect();
    let modules: HashSet<&str> = modules.iter().filter_map(|t| word(Some(t))).collect();
    for name in declared(toks) {
        let uses = uses_of(toks, &name);
        if uses.can_be_called {
            continue;
        }
        let other = format!("{name}_");
        if toks.iter().any(|t| word(Some(t)) == Some(&other)) {
            continue;
        }
        for i in 0..toks.len() {
            let known = word(toks.get(i)).and_then(|w| renamed(w, &name, &other, &modules));
            let Some(known) = known else {
                continue;
            };
            let before = i.checked_sub(1).map(|at| &toks[at].t);
            let after = toks.get(i + 1).map(|t| &t.t);
            let is_of_value = before == Some(&T::Dot) || after == Some(&T::Bang);
            let is_function = before == Some(&T::Fn) || after == Some(&T::LParen);
            if !is_of_value && (is_function || !uses.is_bound) {
                toks[i].t = T::Ident(known);
            }
        }
    }
}
