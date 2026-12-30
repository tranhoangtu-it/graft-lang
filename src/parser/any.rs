//! `dyn Any`. In Rust a trait whose values are asked what they are has a function for it,
//! `fn as_any(&self) -> &dyn Any`, which every type writes as `self`. Here a value of a trait that
//! builds on `Any` is a `dyn Any` as it is, so the trait says that and these functions go.

use super::{Parser, R};
use crate::ast::{Kind, Node};
use crate::lexer::{SyntaxError, Token, T};
use crate::types::Ty;

const NOT_ITSELF: &str = "a function that gives a `dyn Any` gives `self` here, and nothing else can be lent as one; ask the value itself, `value.downcast_ref::<T>()`";
const OF_TEXT: &str = "a `&str` is a `String` here, which would be found under both names; put a `String` in there, `text.to_string()`, and ask for `String`";

fn is_word(t: Option<&Token>, words: &[&str]) -> bool {
    matches!(t.map(|t| &t.t), Some(T::Ident(w)) if words.contains(&w.as_str()))
}

/// Where the result type of the function whose `fn` is at `at` ends, if it is a `dyn Any`.
fn gives_any(toks: &[Token], at: usize) -> Option<usize> {
    let is = |i: usize, t: &T| toks.get(i).is_some_and(|tok| tok.t == *t);
    if !is(at + 2, &T::LParen) {
        return None;
    }
    let close = at + 3 + toks[at + 3..].iter().position(|t| t.t == T::RParen)?;
    let takes_self = toks[at + 3..close]
        .iter()
        .any(|t| matches!(&t.t, T::Ident(w) if w == "self"));
    if !takes_self || !is(close + 1, &T::Arrow) {
        return None;
    }
    let mut next = close + 2;
    let is_box = is_word(toks.get(next), &["Box"]) && is(next + 1, &T::Lt);
    if is_box {
        next += 2;
    } else if is(next, &T::Amp) {
        next += 1;
        next += usize::from(matches!(toks.get(next)?.t, T::Label(_)));
        next += usize::from(is(next, &T::Mut));
    } else {
        return None;
    }
    let is_any = is_word(toks.get(next), &["dyn"])
        && is_word(toks.get(next + 1), &["Any", "std::any::Any", "any::Any"]);
    if !is_any {
        return None;
    }
    next += 2;
    match is_box {
        true => is(next, &T::Gt).then_some(next + 1),
        false => Some(next),
    }
}

/// Takes these functions out of the traits and types of a file, and gives their names.
pub(super) fn take_out(toks: &mut Vec<Token>) -> Result<Vec<String>, SyntaxError> {
    let mut names = Vec::new();
    if !toks
        .iter()
        .any(|t| matches!(&t.t, T::Ident(w) if w.ends_with("Any")))
    {
        return Ok(names);
    }
    let mut at = 0;
    while at < toks.len() {
        let Some(end) = (toks[at].t == T::Fn).then(|| gives_any(toks, at)).flatten() else {
            at += 1;
            continue;
        };
        let inside = toks[end..].iter().map(|t| &t.t).take(3).collect::<Vec<_>>();
        let count = match inside.as_slice() {
            [T::Semi, ..] => 1,
            [T::LBrace, T::Ident(w), T::RBrace] if w == "self" => 3,
            _ => {
                return Err(SyntaxError {
                    code: "E0005",
                    msg: NOT_ITSELF.to_string(),
                    start: toks[at].start,
                    end: toks[end - 1].end,
                })
            }
        };
        if let T::Ident(name) = &toks[at + 1].t {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        if count == 1 {
            builds_on_any(toks, &mut at);
        }
        // `at` has moved with what was put in before it.
        let end = gives_any(toks, at).unwrap_or(end);
        let gone: Vec<Token> = toks.splice(at..end + count, []).collect();
        if let (Some(next), Some(first)) = (toks.get_mut(at), gone.into_iter().next()) {
            next.comments.splice(0..0, first.comments);
        }
    }
    Ok(names)
}

/// Lets the trait around the function at `at` build on `Any`, unless it does already.
fn builds_on_any(toks: &mut Vec<Token>, at: &mut usize) {
    let Some(from) = toks[..*at]
        .iter()
        .rposition(|t| is_word(Some(t), &["trait"]))
    else {
        return;
    };
    let mut depth = 0;
    let mut colon = None;
    let mut end = from + 2;
    for (i, t) in toks.iter().enumerate().skip(from + 2) {
        end = i;
        match &t.t {
            T::Lt => depth += 1,
            T::Gt => depth -= 1,
            T::Colon if depth == 0 && colon.is_none() => colon = Some(i),
            T::LBrace => break,
            T::Ident(w) if w == "where" => break,
            _ => {}
        }
    }
    let has_it = toks[from..end]
        .iter()
        .any(|t| is_word(Some(t), &["Any", "std::any::Any"]));
    if has_it {
        return;
    }
    let new = |t: T| Token {
        t,
        comments: Vec::new(),
        ..toks[end].clone()
    };
    let any = || new(T::Ident("Any".to_string()));
    let (place, more) = match colon {
        Some(colon) => (colon + 1, [any(), new(T::Plus)]),
        None => (end, [new(T::Colon), any()]),
    };
    toks.splice(place..place, more);
    *at += 2;
}

impl Parser {
    /// What `x.downcast_ref::<T>()` and the like are read as, functions that are lent the value.
    /// `Err` with the arguments for any other call.
    pub(super) fn asked_for_type(
        &self,
        name: &str,
        kids: Vec<Node>,
        types: &[Ty],
    ) -> Result<Node, Vec<Node>> {
        if kids.len() != 1 {
            return Err(kids);
        }
        let span = kids[0].span;
        let lent = |mut kids: Vec<Node>, how: &str| {
            let place = super::changes::place_of(kids.swap_remove(0));
            Node::new(Kind::Ref, how, vec![place]).at(span)
        };
        if self.gives_itself.iter().any(|f| f == name) {
            let how = match name.contains("mut") {
                true => "&mut",
                false => "&",
            };
            return Ok(lent(kids, how));
        }
        let (function, how) = match (name, types) {
            ("downcast_ref", [_]) => ("downcast_ref", "&"),
            ("downcast_mut", [_]) => ("downcast_mut", "&mut"),
            ("is", [_]) => ("is_of", "&"),
            ("downcast", [ty]) => {
                return Ok(super::habits::call(
                    &format!("downcast::<{}>", ty.name()),
                    kids,
                ));
            }
            ("type_id", []) if self.asks_types => {
                return Ok(super::habits::call("type_id_of", vec![lent(kids, "&")]));
            }
            _ => return Err(kids),
        };
        let name = format!("{function}::<{}>", types[0].name());
        Ok(super::habits::call(&name, vec![lent(kids, how)]))
    }

    /// Refuses `x.downcast_ref::<&str>()`, which comes next after its name.
    pub(super) fn asks_for_text(&self, path: &str) -> R<()> {
        let last = path.rsplit(['.', ':']).next().unwrap_or(path);
        let is_known = matches!(last, "is" | "downcast_ref" | "downcast_mut" | "downcast");
        if !is_known && !path.ends_with("TypeId::of") {
            return Ok(());
        }
        match self.toks.get(self.pos + 3).map(|t| &t.t) {
            Some(T::Amp) if *self.peek() == T::Colon => self.err("E0005", OF_TEXT.to_string()),
            _ => Ok(()),
        }
    }
}
