//! How far an expression, a type, a pattern and so on go in the tokens of Rust. Nothing is made
//! of them here: the parser reads the text that comes out of a macro.

use super::tokens::{close_of, is_reserved, Frag, Tok, K};

/// How an expression holds together, which says where it needs `( )` around it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Shape {
    /// A name, a call, a field: nothing around it can take a part of it.
    Whole,
    /// `-x`, `&x`
    Prefixed,
    /// `Point { x: 1 }`
    Literal,
    /// Everything else, such as `a + b` or `|x| x`.
    Loose,
}

fn at<'t, 's>(t: &'t [Tok<'s>], i: usize) -> Option<&'t Tok<'s>> {
    t.get(i)
}

fn is(t: &[Tok], i: usize, text: &str) -> bool {
    at(t, i).is_some_and(|t| t.is(text))
}

/// The index past the group that starts at `i`.
fn group(t: &[Tok], i: usize) -> Option<usize> {
    close_of(t, i).map(|end| end + 1)
}

/// Words that no expression starts with, although they are no names.
fn starts_nothing(word: &str) -> bool {
    is_reserved(word)
        && !matches!(
            word,
            "self" | "Self" | "crate" | "super" | "true" | "false" | "async"
        )
}

/// Past `<..>`, whose `>` can be half of a `>>`.
fn angles(t: &[Tok], i: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut j = i;
    while let Some(tok) = at(t, j) {
        match (tok.k, &*tok.s) {
            (K::Open | K::In(_), _) => {
                j = group(t, j)?;
                continue;
            }
            (K::Close | K::Out, _) => return None,
            (K::Punct, "<") => depth += 1,
            (K::Punct, "<<") => depth += 2,
            (K::Punct, ">") => depth -= 1,
            (K::Punct, ">>") => depth -= 2,
            (K::Punct, ";" | "&&" | "||") => return None,
            _ => {}
        }
        j += 1;
        if depth == 0 {
            return Some(j);
        }
        if depth < 0 {
            return None;
        }
    }
    None
}

/// `a::b::<T>::c`; in a type also `Vec<T>` and `Fn(A) -> B`.
fn path(t: &[Tok], i: usize, in_type: bool) -> Option<usize> {
    let mut j = i;
    if is(t, j, "<") {
        j = angles(t, j)?;
        if !is(t, j, "::") {
            return None;
        }
    }
    if is(t, j, "::") {
        j += 1;
    }
    loop {
        let tok = at(t, j)?;
        match tok.k {
            K::Word => {
                let is_name = matches!(&*tok.s, "self" | "Self" | "crate" | "super");
                if is_reserved(&tok.s) && !is_name {
                    return None;
                }
                j += 1;
            }
            K::In(Frag::Ty | Frag::Path | Frag::Ident) => j = group(t, j)?,
            _ => return None,
        }
        if in_type && is(t, j, "<") {
            j = angles(t, j)?;
        } else if in_type && is(t, j, "(") {
            j = group(t, j)?;
            if is(t, j, "->") {
                j = ty(t, j + 1)?;
            }
        }
        if !is(t, j, "::") {
            return Some(j);
        }
        if is(t, j + 1, "<") {
            j = angles(t, j + 1)?;
            if !is(t, j, "::") {
                return Some(j);
            }
        }
        j += 1;
    }
}

fn bounds(t: &[Tok], i: usize) -> Option<usize> {
    let mut j = i;
    loop {
        if is(t, j, "?") {
            j += 1;
        }
        if is(t, j, "for") {
            j = angles(t, j + 1)?;
        }
        j = match at(t, j)?.k {
            K::Life => j + 1,
            K::Open => group(t, j)?,
            _ => path(t, j, true)?,
        };
        if !is(t, j, "+") {
            return Some(j);
        }
        j += 1;
    }
}

pub(super) fn ty(t: &[Tok], i: usize) -> Option<usize> {
    let tok = at(t, i)?;
    match (tok.k, &*tok.s) {
        (K::Open, "(" | "[") => group(t, i),
        (K::In(Frag::Ty | Frag::Path), _) => {
            let end = group(t, i)?;
            match is(t, end, "::") {
                true => path(t, i, true),
                false => Some(end),
            }
        }
        (K::Punct, "&" | "&&") => {
            let mut j = i + 1;
            if at(t, j).is_some_and(|t| t.k == K::Life) {
                j += 1;
            }
            if is(t, j, "mut") {
                j += 1;
            }
            ty(t, j)
        }
        (K::Punct, "*") => (is(t, i + 1, "const") || is(t, i + 1, "mut"))
            .then(|| ty(t, i + 2))
            .flatten(),
        (K::Punct, "!") => Some(i + 1),
        (K::Word, "dyn" | "impl") => bounds(t, i + 1),
        (K::Word, "for") => ty(t, angles(t, i + 1)?),
        (K::Word, "unsafe") => ty(t, i + 1),
        // `extern "C" fn()`
        (K::Word, "extern") => match fragment(Frag::Literal, t, i + 1) {
            Some(end) => ty(t, end),
            None => ty(t, i + 1),
        },
        (K::Word, "fn") => {
            let end = is(t, i + 1, "(").then(|| group(t, i + 1)).flatten()?;
            match is(t, end, "->") {
                true => ty(t, end + 1),
                false => Some(end),
            }
        }
        (K::Word, _) if is(t, i + 1, "!") && at(t, i + 2).is_some_and(|t| t.k == K::Open) => {
            group(t, i + 2)
        }
        _ => path(t, i, true),
    }
}

/// `if let P = x && y`: the condition before a block.
fn condition(t: &[Tok], i: usize) -> Option<usize> {
    let mut j = i;
    loop {
        if is(t, j, "let") {
            j = pattern(t, j + 1, true)?;
            if !is(t, j, "=") {
                return None;
            }
            j += 1;
        }
        j = operation(t, j, true, true)?;
        if !is(t, j, "&&") {
            return Some(j);
        }
        j += 1;
    }
}

fn block(t: &[Tok], i: usize) -> Option<usize> {
    match at(t, i)?.k {
        K::In(Frag::Block) => group(t, i),
        _ => is(t, i, "{").then(|| group(t, i)).flatten(),
    }
}

/// `if`, `match`, a loop or a block, at `i`. None if it is none of these.
fn with_block(t: &[Tok], i: usize) -> Option<usize> {
    let tok = at(t, i)?;
    if tok.k == K::Life && is(t, i + 1, ":") {
        return with_block(t, i + 2);
    }
    match (tok.k, &*tok.s) {
        (K::Open, "{") => group(t, i),
        (K::Word, "if") => {
            let end = block(t, condition(t, i + 1)?)?;
            if !is(t, end, "else") {
                return Some(end);
            }
            match is(t, end + 1, "if") {
                true => with_block(t, end + 1),
                false => block(t, end + 1),
            }
        }
        (K::Word, "while") => block(t, condition(t, i + 1)?),
        (K::Word, "match") => block(t, expression(t, i + 1, true)?),
        (K::Word, "for") => {
            let end = pattern(t, i + 1, true)?;
            match is(t, end, "in") {
                true => block(t, expression(t, end + 1, true)?),
                false => None,
            }
        }
        (K::Word, "loop" | "unsafe" | "async") if is(t, i + 1, "move") => block(t, i + 2),
        (K::Word, "loop" | "unsafe" | "async" | "const") => block(t, i + 1),
        _ => None,
    }
}

fn closure(t: &[Tok], i: usize, in_header: bool) -> Option<usize> {
    let mut j = i;
    if is(t, j, "move") {
        j += 1;
    }
    if is(t, j, "||") {
        j += 1;
    } else if is(t, j, "|") {
        j += 1;
        while !is(t, j, "|") {
            j = match at(t, j)?.k {
                K::Open | K::In(_) => group(t, j)?,
                K::Close | K::Out => return None,
                _ => j + 1,
            };
        }
        j += 1;
    } else {
        return None;
    }
    if is(t, j, "->") {
        return block(t, ty(t, j + 1)?);
    }
    expression(t, j, in_header)
}

/// One operand with all that follows it closely, and its shape.
fn operand(t: &[Tok], i: usize, in_header: bool) -> Option<(usize, Shape)> {
    let tok = at(t, i)?;
    let loose = |end: usize| Some((end, Shape::Loose));
    match (tok.k, &*tok.s) {
        (K::Punct, "-" | "!" | "*") => {
            let (end, _) = operand(t, i + 1, in_header)?;
            return Some((end, Shape::Prefixed));
        }
        (K::Punct, "&" | "&&") => {
            let next = if is(t, i + 1, "mut") { i + 2 } else { i + 1 };
            let (end, _) = operand(t, next, in_header)?;
            return Some((end, Shape::Prefixed));
        }
        (K::Punct, ".." | "..=") => {
            return match operation(t, i + 1, in_header, false) {
                Some(end) => loose(end),
                None => loose(i + 1),
            }
        }
        (K::Word, "return" | "break" | "continue") => {
            let mut j = i + 1;
            if at(t, j).is_some_and(|t| t.k == K::Life) {
                j += 1;
            }
            return loose(expression(t, j, in_header).unwrap_or(j));
        }
        _ => {}
    }
    if let Some(end) = closure(t, i, in_header) {
        return loose(end);
    }
    let (mut j, mut shape) = match with_block(t, i) {
        Some(end) => (end, Shape::Loose),
        None => primary(t, i, in_header)?,
    };
    // `f(x)`, `v[i]`, `x.y`, `x?`
    loop {
        let Some(tok) = at(t, j) else { break };
        match (tok.k, &*tok.s) {
            (K::Punct, "?") => j += 1,
            (K::Open, "(" | "[") => j = group(t, j)?,
            (K::Punct, ".") => {
                j = match at(t, j + 1)?.k {
                    K::Word | K::Lit => j + 2,
                    K::In(_) => group(t, j + 1)?,
                    _ => return None,
                };
                if is(t, j, "::") && is(t, j + 1, "<") {
                    j = angles(t, j + 1)?;
                }
            }
            _ => break,
        }
        shape = Shape::Whole;
    }
    Some((j, shape))
}

fn primary(t: &[Tok], i: usize, in_header: bool) -> Option<(usize, Shape)> {
    let tok = at(t, i)?;
    let end = match (tok.k, &*tok.s) {
        (K::Lit, _) => return Some((i + 1, Shape::Whole)),
        (K::Open, _) => return Some((group(t, i)?, Shape::Whole)),
        (K::In(Frag::Ty | Frag::Path | Frag::Ident), _) => path(t, i, false)?,
        (K::In(_), _) => return Some((group(t, i)?, Shape::Whole)),
        (K::Word, "true" | "false") => return Some((i + 1, Shape::Whole)),
        (K::Word, word) if starts_nothing(word) => return None,
        (K::Word, _) | (K::Punct, "<" | "::") => path(t, i, false)?,
        _ => return None,
    };
    if is(t, end, "!") && at(t, end + 1).is_some_and(|t| t.k == K::Open) {
        return Some((group(t, end + 1)?, Shape::Whole));
    }
    if is(t, end, "{") && !in_header {
        return Some((group(t, end)?, Shape::Literal));
    }
    Some((end, Shape::Whole))
}

fn is_operator(tok: &Tok) -> bool {
    tok.k == K::Punct
        && matches!(
            &*tok.s,
            "+" | "-"
                | "*"
                | "/"
                | "%"
                | "&"
                | "|"
                | "^"
                | "<<"
                | ">>"
                | "&&"
                | "||"
                | "=="
                | "!="
                | "<"
                | "<="
                | ">"
                | ">="
                | "="
                | "+="
                | "-="
                | "*="
                | "/="
                | "%="
                | "&="
                | "|="
                | "^="
                | "<<="
                | ">>="
        )
}

/// Operands with the operators between them. In a condition with a `let`, `&&` ends it.
fn operation(t: &[Tok], i: usize, in_header: bool, before_let: bool) -> Option<usize> {
    let (mut j, _) = operand(t, i, in_header)?;
    while let Some(tok) = at(t, j) {
        if tok.is("as") {
            j = ty(t, j + 1)?;
        } else if tok.is("..") || tok.is("..=") {
            // `a..` can end there.
            j = match is(t, j + 1, "{") && in_header {
                true => return Some(j + 1),
                false => match operand(t, j + 1, in_header) {
                    Some((end, _)) => end,
                    None => return Some(j + 1),
                },
            };
        } else if is_operator(tok) {
            if before_let && tok.is("&&") && is(t, j + 1, "let") {
                return Some(j);
            }
            // The two halves of a `>>`.
            let two = tok.is(">") && tok.glued && (is(t, j + 1, ">") || is(t, j + 1, ">="));
            j = operand(t, j + 1 + usize::from(two), in_header)?.0;
        } else {
            break;
        }
    }
    Some(j)
}

pub(super) fn expression(t: &[Tok], i: usize, in_header: bool) -> Option<usize> {
    operation(t, i, in_header, false)
}

/// The shape of tokens that are one expression, all of them.
pub(super) fn shape(t: &[Tok]) -> Option<Shape> {
    if let (Some(K::In(_)), Some(end)) = (t.first().map(|t| t.k), close_of(t, 0)) {
        if end + 1 == t.len() {
            return shape(&t[1..end]);
        }
    }
    let end = expression(t, 0, false)?;
    if end != t.len() {
        return None;
    }
    match operand(t, 0, false) {
        Some((end, shape)) if end == t.len() => Some(shape),
        _ => Some(Shape::Loose),
    }
}

/// A pattern, with `|` between several of them if `takes_all`.
pub(super) fn pattern(t: &[Tok], i: usize, takes_all: bool) -> Option<usize> {
    let mut j = i;
    if takes_all && is(t, j, "|") {
        j += 1;
    }
    loop {
        j = one_pattern(t, j)?;
        if !takes_all || !is(t, j, "|") {
            return Some(j);
        }
        j += 1;
    }
}

fn one_pattern(t: &[Tok], i: usize) -> Option<usize> {
    let tok = at(t, i)?;
    let mut end = match (tok.k, &*tok.s) {
        (K::Punct, "&" | "&&") | (K::Word, "mut" | "ref" | "box") => return one_pattern(t, i + 1),
        (K::Word, "_") => return Some(i + 1),
        (K::Word, "const") => return block(t, i + 1),
        (K::Punct, "-") => at(t, i + 1).filter(|t| t.k == K::Lit).map(|_| i + 2)?,
        (K::Punct, "..") => return Some(i + 1),
        (K::Punct, "..=") => i,
        (K::Lit, _) | (K::Word, "true" | "false") => i + 1,
        (K::Open, "(" | "[") => return group(t, i),
        (K::In(Frag::Ty | Frag::Path | Frag::Ident), _) | (K::Word, _) | (K::Punct, "<" | "::") => {
            path(t, i, false)?
        }
        (K::In(_), _) => group(t, i)?,
        _ => return None,
    };
    if is(t, end, "!") && at(t, end + 1).is_some_and(|t| t.k == K::Open) {
        return group(t, end + 1);
    }
    if is(t, end, "(") || is(t, end, "{") {
        return group(t, end);
    }
    if is(t, end, "@") {
        return one_pattern(t, end + 1);
    }
    if is(t, end, "..=") || is(t, end, "..") || is(t, end, "...") {
        end += 1;
        let from = if is(t, end, "-") { end + 1 } else { end };
        return Some(match at(t, from).map(|t| t.k) {
            Some(K::Lit) => from + 1,
            Some(K::In(_)) => group(t, from)?,
            Some(K::Word) if !is(t, from, "if") => path(t, from, false)?,
            _ => end,
        });
    }
    Some(end)
}

/// The words an item starts with, past its attributes and `pub`.
fn item_word(t: &[Tok], i: usize) -> Option<usize> {
    let mut j = i;
    while is(t, j, "#") {
        j = group(t, j + 1)?;
    }
    if is(t, j, "pub") {
        j += 1;
        if is(t, j, "(") {
            j = group(t, j)?;
        }
    } else if at(t, j).is_some_and(|t| t.k == K::In(Frag::Vis)) {
        j = group(t, j)?;
    }
    let mut first = j;
    while is(t, first, "async") || is(t, first, "unsafe") || is(t, first, "default") {
        first += 1;
    }
    if is(t, first, "const") && is(t, first + 1, "fn") {
        first += 1;
    }
    let word = at(t, first).filter(|t| t.is_word())?;
    let is_item = match &*word.s {
        "fn" | "struct" | "enum" | "impl" | "trait" | "mod" | "use" | "type" | "extern" => true,
        "const" | "static" => !is(t, first + 1, "{"),
        "union" => at(t, first + 1).is_some_and(Tok::is_word),
        "macro_rules" => is(t, first + 1, "!"),
        _ => false,
    };
    is_item.then_some(first)
}

pub(super) fn is_item(t: &[Tok]) -> bool {
    item_word(t, 0).is_some()
}

fn item(t: &[Tok], i: usize) -> Option<usize> {
    if at(t, i)?.k == K::In(Frag::Item) {
        return group(t, i);
    }
    let first = item_word(t, i)?;
    let to_semicolon = ["const", "static", "use", "type"];
    let ends_with_it = to_semicolon.iter().any(|w| is(t, first, w));
    let mut j = first;
    while let Some(tok) = at(t, j) {
        if tok.is(";") {
            return Some(j + 1);
        }
        let is_body = tok.is("{") && !ends_with_it;
        j = match tok.k {
            K::Open | K::In(_) => group(t, j)?,
            K::Close | K::Out => return None,
            _ => j + 1,
        };
        if is_body {
            return Some(j);
        }
    }
    None
}

/// One statement without its `;`.
fn statement(t: &[Tok], i: usize) -> Option<usize> {
    if at(t, i)?.k == K::In(Frag::Stmt) {
        return group(t, i);
    }
    // `;` alone is one, so `$($s:stmt)*` takes several with it between them.
    if is(t, i, ";") {
        return Some(i + 1);
    }
    if !is(t, i, "let") {
        return item(t, i).or_else(|| expression(t, i, false));
    }
    let mut j = i + 1;
    while let Some(tok) = at(t, j) {
        match tok.k {
            _ if tok.is(";") => break,
            K::Open | K::In(_) => j = group(t, j)?,
            K::Close | K::Out => break,
            _ => j += 1,
        }
    }
    Some(j)
}

/// The last statement of a sequence, as a range of the tokens. None if they are none.
pub(super) fn last_statement(t: &[Tok]) -> Option<usize> {
    let mut start = 0;
    let mut i = 0;
    while i < t.len() {
        if is(t, i, ";") {
            i += 1;
            continue;
        }
        start = i;
        i = with_block(t, i)
            .filter(|end| at(t, *end).is_none_or(|next| !next.is(".") && !next.is("?")))
            .or_else(|| statement(t, i))?;
    }
    Some(start)
}

/// Whether the statement at the start is one that no `;` has to follow.
pub(super) fn is_closed(t: &[Tok]) -> bool {
    if t.first().is_some_and(Tok::is_hidden) && close_of(t, 0) == Some(t.len() - 1) {
        return is_closed(&t[1..t.len() - 1]);
    }
    // A block can have a value that nobody asks for.
    is_item(t) || !is(t, 0, "{") && with_block(t, 0) == Some(t.len())
}

/// Where the fragment at `i` ends, if there is one.
pub(super) fn fragment(frag: Frag, t: &[Tok], i: usize) -> Option<usize> {
    if frag == Frag::Vis {
        return Some(match at(t, i) {
            Some(tok) if tok.k == K::In(Frag::Vis) => group(t, i)?,
            Some(tok) if tok.is("pub") && is(t, i + 1, "(") => {
                let inside = at(t, i + 2).map_or("", |t| &t.s);
                match matches!(inside, "crate" | "super" | "self" | "in") {
                    true => group(t, i + 1)?,
                    false => i + 1,
                }
            }
            Some(tok) if tok.is("pub") => i + 1,
            _ => i,
        });
    }
    let tok = at(t, i)?;
    match frag {
        Frag::Ident => (tok.is_word() && tok.s != "_").then_some(i + 1),
        Frag::Lifetime => (tok.k == K::Life).then_some(i + 1),
        Frag::Tt => match tok.k {
            K::Open | K::In(_) => group(t, i),
            K::Close | K::Out => None,
            _ => Some(i + 1),
        },
        Frag::Expr if tok.k == K::In(Frag::Ty) => None,
        Frag::Expr => expression(t, i, false),
        Frag::Ty => ty(t, i),
        Frag::Literal => match tok.k {
            K::In(Frag::Literal | Frag::Expr) => {
                let end = close_of(t, i)?;
                (fragment(Frag::Literal, &t[..end], i + 1) == Some(end)).then_some(end + 1)
            }
            K::Lit => Some(i + 1),
            K::Word => matches!(&*tok.s, "true" | "false").then_some(i + 1),
            _ if tok.is("-") => match at(t, i + 1)?.is("-") {
                true => None,
                false => fragment(Frag::Literal, t, i + 1),
            },
            _ => None,
        },
        Frag::Pat => pattern(t, i, true),
        Frag::PatParam => pattern(t, i, false),
        Frag::Stmt => statement(t, i),
        Frag::Block => block(t, i),
        Frag::Path => path(t, i, true),
        Frag::Item => item(t, i).or_else(|| {
            // The call of another macro.
            let end = path(t, i, false).filter(|end| is(t, *end, "!"))?;
            let is_whole = is(t, end + 1, "{");
            let end = group(t, end + 1)?;
            match is_whole {
                true => Some(end),
                false => is(t, end, ";").then_some(end + 1),
            }
        }),
        Frag::Meta if tok.k == K::In(Frag::Meta) => group(t, i),
        Frag::Meta => {
            let end = path(t, i, false)?;
            match at(t, end) {
                Some(next) if next.k == K::Open => group(t, end),
                Some(next) if next.is("=") => expression(t, end + 1, false),
                _ => Some(end),
            }
        }
        Frag::Vis => None,
    }
}
