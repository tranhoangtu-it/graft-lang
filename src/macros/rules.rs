//! The rules of one `macro_rules!`: reading them, finding the first that fits a call, and
//! writing out what it stands for.

use super::extent::fragment;
use super::tokens::{close_of, Frag, Tok, K};

/// A part of a rule, on either side of its `=>`.
enum Part<'s> {
    Tok(Tok<'s>),
    Group(Tok<'s>, Vec<Part<'s>>, Tok<'s>),
    /// `$x:expr` before the arrow, `$x` behind it.
    Var(String, Option<Frag>, Tok<'s>),
    /// `$( .. ),*`
    Repeat(Vec<Part<'s>>, Option<Tok<'s>>, char),
}

struct Rule<'s> {
    pattern: Vec<Part<'s>>,
    body: Vec<Part<'s>>,
}

pub(super) struct Macro<'s> {
    pub(super) name: String,
    rules: Vec<Rule<'s>>,
    /// Where its definition ends among the tokens it was read from.
    pub(super) end: usize,
    /// All words in it.
    pub(super) words: Vec<String>,
    /// Which macros wrote its tokens, 0 for the file. More than one if a macro defines it.
    pub(super) origins: Vec<u32>,
}

/// What a variable of the pattern stands for.
enum Bound<'s> {
    One(Frag, Vec<Tok<'s>>),
    Many(Vec<Bound<'s>>),
}

type Found<'s> = Vec<(String, Bound<'s>)>;

fn is_dollar(t: Option<&Tok>) -> bool {
    t.is_some_and(|t| t.is("$"))
}

/// Reads one side of a rule.
fn parts<'s>(t: &[Tok<'s>], is_pattern: bool) -> Result<Vec<Part<'s>>, String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < t.len() {
        let tok = &t[i];
        if tok.k == K::Open {
            let end = close_of(t, i).ok_or("a bracket is not closed")?;
            let inside = parts(&t[i + 1..end], is_pattern)?;
            out.push(Part::Group(tok.clone(), inside, t[end].clone()));
            i = end + 1;
            continue;
        }
        if !is_dollar(Some(tok)) {
            out.push(Part::Tok(tok.clone()));
            i += 1;
            continue;
        }
        let is_mark = |t: &&Tok| t.is_word() || t.is("(");
        let Some(next) = t.get(i + 1).filter(is_mark) else {
            // Nothing but a `$`.
            out.push(Part::Tok(tok.clone()));
            i += 1;
            continue;
        };
        if next.is("(") {
            let end = close_of(t, i + 1).ok_or("a bracket is not closed")?;
            let inside = parts(&t[i + 2..end], is_pattern)?;
            let how = |i: usize| {
                let tok = t.get(i)?;
                let c = tok.s.chars().next()?;
                (tok.k == K::Punct && tok.s.len() == 1 && "*+?".contains(c)).then_some(c)
            };
            let (sep, op, after) = match (how(end + 1), how(end + 2)) {
                (Some(op), _) => (None, op, end + 2),
                (None, Some(op)) => (t.get(end + 1).cloned(), op, end + 3),
                _ => return Err("`$( .. )` needs a `*`, a `+` or a `?` behind it".to_string()),
            };
            out.push(Part::Repeat(inside, sep, op));
            i = after;
            continue;
        }
        if next.s == "crate" {
            out.push(Part::Tok(next.clone()));
            i += 2;
            continue;
        }
        let name = next.s.to_string();
        if !is_pattern {
            out.push(Part::Var(name, None, next.clone()));
            i += 2;
            continue;
        }
        let kind = t
            .get(i + 3)
            .filter(|_| t.get(i + 2).is_some_and(|t| t.is(":")));
        let Some(kind) = kind else {
            return Err(format!(
                "`${name}` says no kind, as `${name}:expr` or `${name}:ident` does"
            ));
        };
        let Some(frag) = Frag::named(&kind.s) else {
            return Err(format!(
                "`{}` is no kind of fragment; there are ident, expr, ty, tt, literal, pat, stmt, block, path, lifetime, vis, item and meta",
                kind.s
            ));
        };
        out.push(Part::Var(name, Some(frag), next.clone()));
        i += 4;
    }
    Ok(out)
}

fn names<'p>(parts: &'p [Part], out: &mut Vec<&'p str>) {
    for part in parts {
        match part {
            Part::Tok(_) => {}
            Part::Group(_, inside, _) | Part::Repeat(inside, ..) => names(inside, out),
            Part::Var(name, ..) => out.push(name),
        }
    }
}

impl<'s> Macro<'s> {
    /// Reads `macro_rules! name { .. }`, which starts at `at`.
    pub(super) fn read(t: &[Tok<'s>], at: usize) -> Result<Macro<'s>, String> {
        let name = t.get(at + 2).filter(|t| t.is_word());
        let open = t.get(at + 3).filter(|t| t.k == K::Open);
        let (Some(name), Some(open)) = (name, open) else {
            return Err("a macro is written `macro_rules! name { (pattern) => { text }; }`".into());
        };
        let end = close_of(t, at + 3).ok_or("a bracket is not closed")?;
        let needs_semicolon = !open.is("{") && t.get(end + 1).is_some_and(|t| t.is(";"));
        let own: Vec<Tok> = t[at + 4..end]
            .iter()
            .map(|t| Tok {
                at: None,
                ..t.clone()
            })
            .collect();
        let mut rules = Vec::new();
        let mut i = 0;
        while i < own.len() {
            let wrong = || {
                format!(
                    "a rule of `{}!` is written `(pattern) => {{ text }}`",
                    name.s
                )
            };
            let left = close_of(&own, i)
                .filter(|_| own[i].k == K::Open)
                .ok_or_else(wrong)?;
            let has_arrow = own.get(left + 1).is_some_and(|t| t.is("=>"));
            let from = left + 2;
            let right = close_of(&own, from)
                .filter(|_| has_arrow && own[from].k == K::Open)
                .ok_or_else(wrong)?;
            rules.push(Rule {
                pattern: parts(&own[i + 1..left], true)?,
                body: parts(&own[from + 1..right], false)?,
            });
            i = right + 1;
            if own.get(i).is_some_and(|t| t.is(";")) {
                i += 1;
            }
        }
        let mut origins = vec![0];
        for tok in &own {
            if !origins.contains(&tok.mark) {
                origins.push(tok.mark);
            }
        }
        let words = own.iter().filter(|t| t.is_word());
        Ok(Macro {
            name: name.s.to_string(),
            rules,
            end: end + 1 + usize::from(needs_semicolon),
            words: words.map(|t| t.s.to_string()).collect(),
            origins,
        })
    }

    /// What a call with these arguments stands for, by the first rule that fits. What is not
    /// from the arguments bears the mark, or one of those behind it, by its origin.
    pub(super) fn written(
        &self,
        args: &[Tok<'s>],
        mark: u32,
        most: usize,
    ) -> Result<Vec<Tok<'s>>, String> {
        let fits = |args: &[Tok<'s>]| {
            self.rules.iter().find_map(|rule| {
                let mut found = Vec::new();
                matches(&rule.pattern, args, 0, true, &mut found).map(|_| (rule, found))
            })
        };
        // A type can end in the middle of a `>>`.
        let (rule, found) = fits(args)
            .or_else(|| fits(&halved(args)?))
            .ok_or_else(|| self.no_rule(args))?;
        let env: Vec<(&str, &Bound)> = found.iter().map(|(n, b)| (n.as_str(), b)).collect();
        let mut out = Vec::new();
        self.write(&rule.body, &env, mark, most, &mut out)?;
        Ok(out)
    }

    fn no_rule(&self, args: &[Tok]) -> String {
        const SHOWN: usize = 60;
        let all = super::tokens::stringified(args);
        let mut text: String = all.chars().take(SHOWN).collect();
        if text.len() < all.len() {
            text.push_str(" ..");
        }
        match self.rules.len() {
            1 => format!("the rule of `{}!` does not fit `{text}`", self.name),
            count => format!(
                "none of the {count} rules of `{}!` fits `{text}`",
                self.name
            ),
        }
    }

    fn write(
        &self,
        parts: &[Part<'s>],
        env: &[(&str, &Bound<'s>)],
        mark: u32,
        most: usize,
        out: &mut Vec<Tok<'s>>,
    ) -> Result<(), String> {
        let own = |tok: &Tok<'s>| {
            let origin = self.origins.iter().position(|o| *o == tok.mark);
            Tok {
                mark: mark + origin.unwrap_or(0) as u32,
                ..tok.clone()
            }
        };
        for part in parts {
            if out.len() > most {
                return Err(format!(
                    "`{}!` stands for more text than fits here",
                    self.name
                ));
            }
            match part {
                Part::Tok(tok) => out.push(own(tok)),
                Part::Group(open, inside, close) => {
                    out.push(own(open));
                    self.write(inside, env, mark, most, out)?;
                    out.push(own(close));
                }
                Part::Var(name, _, tok) => {
                    let found = env.iter().rev().find(|(n, _)| n == name);
                    match found {
                        Some((_, Bound::One(frag, all))) => put(*frag, all, tok, out),
                        Some((_, Bound::Many(_))) => {
                            return Err(format!(
                                "`${name}` stands for several things in `{}!`, and goes into `$( .. )*`",
                                self.name
                            ))
                        }
                        // It is what it looks like, as in a macro that makes a macro.
                        None => {
                            out.push(Tok {
                                glued: true,
                                mark,
                                ..Tok::made(K::Punct, "$")
                            });
                            out.push(own(tok));
                        }
                    }
                }
                Part::Repeat(inside, sep, _) => {
                    let mut used = Vec::new();
                    names(inside, &mut used);
                    let mut count = None;
                    for (name, bound) in env {
                        let Bound::Many(all) = bound else { continue };
                        if !used.contains(name) || !is_last(env, name, bound) {
                            continue;
                        }
                        if count.is_some_and(|c| c != all.len()) {
                            return Err(format!(
                                "`${name}` of `{}!` does not stand for as many things as what it is beside",
                                self.name
                            ));
                        }
                        count = Some(all.len());
                    }
                    let Some(count) = count else {
                        return Err(format!(
                            "nothing in a `$( .. )` of `{}!` says how often it is written",
                            self.name
                        ));
                    };
                    for k in 0..count {
                        if let Some(sep) = sep.as_ref().filter(|_| k > 0) {
                            out.push(Tok {
                                glued: false,
                                ..own(sep)
                            });
                        }
                        let mut inner = env.to_vec();
                        for (name, bound) in env {
                            if let Bound::Many(all) = bound {
                                if used.contains(name) && is_last(env, name, bound) {
                                    inner.push((name, &all[k]));
                                }
                            }
                        }
                        self.write(inside, &inner, mark, most, out)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// Whether this is what the name stands for here: a repetition gives it a new meaning.
fn is_last(env: &[(&str, &Bound)], name: &str, bound: &Bound) -> bool {
    let last = env.iter().rev().find(|(n, _)| *n == name);
    last.is_some_and(|(_, b)| std::ptr::eq(*b, bound))
}

/// Writes what a variable stands for.
fn put<'s>(frag: Frag, all: &[Tok<'s>], place: &Tok, out: &mut Vec<Tok<'s>>) {
    let from = out.len();
    if !frag.is_loose() && !all.is_empty() {
        out.push(Tok {
            glued: true,
            ..Tok::made(K::In(frag), "")
        });
    }
    out.extend(all.iter().cloned());
    if frag != Frag::Tt {
        if let Some(last) = out[from..].last_mut() {
            last.glued = false;
            last.ends_line = place.ends_line;
        }
    }
    if !frag.is_loose() && !all.is_empty() {
        out.push(Tok::made(K::Out, ""));
    }
}

/// The same tokens with every `>>` as two. None if there is none.
fn halved<'s>(t: &[Tok<'s>]) -> Option<Vec<Tok<'s>>> {
    if !t.iter().any(|t| t.is(">>")) {
        return None;
    }
    let mut out = Vec::with_capacity(t.len() + 2);
    for tok in t {
        if !tok.is(">>") {
            out.push(tok.clone());
            continue;
        }
        out.push(Tok {
            s: ">".into(),
            glued: true,
            ..tok.clone()
        });
        out.push(Tok {
            s: ">".into(),
            at: tok.at.map(|at| at + 1),
            ..tok.clone()
        });
    }
    Some(out)
}

/// Whether the parts fit what stands from `i` on: where they end, and what they found. With
/// `whole` they have to end where the tokens do.
fn matches<'s>(
    parts: &[Part<'s>],
    t: &[Tok<'s>],
    i: usize,
    whole: bool,
    found: &mut Found<'s>,
) -> Option<usize> {
    let mut at = i;
    for (k, part) in parts.iter().enumerate() {
        at = match part {
            Part::Tok(tok) => t.get(at).filter(|t| t.same(tok)).map(|_| at + 1)?,
            Part::Group(open, inside, _) => {
                let end = t
                    .get(at)
                    .filter(|t| t.same(open))
                    .and_then(|_| close_of(t, at))?;
                matches(inside, &t[..end], at + 1, true, found)?;
                end + 1
            }
            Part::Var(name, frag, _) => {
                let frag = (*frag)?;
                let end = fragment(frag, t, at)?;
                found.push((name.clone(), Bound::One(frag, t[at..end].to_vec())));
                end
            }
            Part::Repeat(inside, sep, op) => {
                let rest = &parts[k + 1..];
                return repeated(inside, sep.as_ref(), *op, t, at, rest, whole, found);
            }
        };
    }
    (!whole || at == t.len()).then_some(at)
}

/// The same for a repetition and the parts behind it. It takes as much as it can, and less if
/// what is behind it does not fit then.
#[allow(clippy::too_many_arguments)]
fn repeated<'s>(
    inside: &[Part<'s>],
    sep: Option<&Tok<'s>>,
    op: char,
    t: &[Tok<'s>],
    i: usize,
    rest: &[Part<'s>],
    whole: bool,
    found: &mut Found<'s>,
) -> Option<usize> {
    let mut used = Vec::new();
    names(inside, &mut used);
    let mut all: Vec<Vec<Bound>> = used.iter().map(|_| Vec::new()).collect();
    let mut ends = vec![i];
    while op != '?' || ends.len() == 1 {
        let at = *ends.last()?;
        let from = match sep.filter(|_| ends.len() > 1) {
            Some(sep) if t.get(at).is_some_and(|t| t.same(sep)) => at + 1,
            Some(_) => break,
            None => at,
        };
        let mut inner = Vec::new();
        let Some(end) = matches(inside, t, from, false, &mut inner) else {
            break;
        };
        // One that takes nothing would fit without an end.
        if end == from {
            break;
        }
        for (name, bound) in inner {
            if let Some(k) = used.iter().position(|u| *u == name) {
                all[k].push(bound);
            }
        }
        ends.push(end);
    }
    let least = usize::from(op == '+');
    let before = found.len();
    while ends.len() > least {
        let at = ends.pop()?;
        all.iter_mut().for_each(|a| a.truncate(ends.len()));
        let bounds = all.iter_mut().map(|a| Bound::Many(std::mem::take(a)));
        found.extend(used.iter().map(|n| (*n).to_string()).zip(bounds));
        let mine = found.len();
        if let Some(end) = matches(rest, t, at, whole, found) {
            return Some(end);
        }
        found.truncate(mine);
        for (a, (_, bound)) in all.iter_mut().zip(found.drain(before..)) {
            if let Bound::Many(back) = bound {
                *a = back;
            }
        }
    }
    None
}
