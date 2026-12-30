//! What a file says about types that is needed before the place where it stands: the types that
//! type parameters have when none is written, `struct Map<K, V, S = Fnv>`, and those that an
//! `impl` gives to a trait, `type Id = u32;`, for `<User as Entity>::Id`.

use std::collections::HashMap;

use crate::lexer::{Token, T};
use crate::projected::{following, follows};
use crate::traits::SELF;
use crate::types::{intern, Ty};

use super::traits::closing;
use super::{habits, Parser, R};

/// The names of the type parameters of a declaration and what they are if nothing is written.
#[derive(Clone, Default)]
pub(super) struct Defaults {
    names: Vec<String>,
    types: Vec<Option<Ty>>,
}

/// `type name = is;` in an `impl` for the type `of`, both with `Ty::Param` for the type
/// parameters `names`.
#[derive(Clone)]
pub(super) struct Given {
    names: Vec<&'static str>,
    of: Ty,
    name: String,
    is: Ty,
}

/// The type parameters between the `<` at `open` and its `>`, and where that is.
pub(super) fn names_between(toks: &[Token], open: usize) -> (Vec<&str>, usize) {
    let (mut depth, mut is_start, mut names) = (0, false, Vec::new());
    for (i, t) in toks.iter().enumerate().skip(open) {
        match &t.t {
            T::Lt | T::LParen | T::LBracket => {
                depth += 1;
                is_start = depth == 1;
            }
            T::Gt | T::RParen | T::RBracket => depth -= 1,
            T::Shr => depth -= 2,
            T::Comma if depth == 1 => is_start = true,
            T::Ident(name) if is_start => {
                names.push(name.as_str());
                is_start = false;
            }
            T::LBrace | T::Semi | T::Eof => return (names, i),
            _ => {}
        }
        if depth <= 0 {
            return (names, i);
        }
    }
    (names, toks.len())
}

/// Where the type parameters end that begin with the `<` at `open`, and whether one of them has a
/// type to begin with.
fn end_of_params(toks: &[Token], open: usize) -> (usize, bool) {
    let (mut depth, mut has_default) = (0, false);
    for (i, t) in toks.iter().enumerate().skip(open) {
        match t.t {
            T::Lt | T::LParen | T::LBracket => depth += 1,
            T::Gt | T::RParen | T::RBracket => depth -= 1,
            T::Shr => depth -= 2,
            T::Assign if depth == 1 => has_default = true,
            // `Eq = Vec<T>>=`, which no declaration has, and `Fn(A) -> B`, which is one token.
            T::LBrace | T::Semi | T::Eof => return (i, has_default),
            _ => {}
        }
        if depth <= 0 {
            return (i + 1, has_default);
        }
    }
    (toks.len(), has_default)
}

/// A trait that the file has for functions alone, `impl<T, F: Fn(&str) -> T> Parser<T> for F`:
/// what has it is a function. `names` are the type parameters of the `impl`.
#[derive(Clone)]
pub(super) struct OfFunctions {
    names: Vec<String>,
    args: &'static [Ty],
    is: Ty,
}

impl OfFunctions {
    /// The type of the functions that have the trait with these type arguments.
    pub(super) fn with(&self, given: &[Ty]) -> Option<Ty> {
        let mut is = HashMap::new();
        for (arg, given) in self.args.iter().zip(given) {
            match arg {
                Ty::Named(name, []) if self.names.iter().any(|n| n == name) => {
                    is.insert(*name, *given);
                }
                arg if arg == given => {}
                _ => return None,
            }
        }
        let mut is_known = true;
        let ty = self.is.map(&mut |t| match t {
            Ty::Named(name, []) if self.names.iter().any(|n| n == name) => {
                is_known &= is.contains_key(name);
                is.get(name).copied()
            }
            _ => None,
        });
        (is_known && self.args.len() == given.len()).then_some(ty)
    }
}

impl Parser {
    /// Reads which traits only functions have.
    pub(super) fn read_function_traits(&mut self) {
        let mut found: HashMap<String, Option<OfFunctions>> = HashMap::new();
        for start in 0..self.toks.len() {
            let before = start.checked_sub(1).map(|at| &self.toks[at].t);
            let begins = matches!(
                before,
                None | Some(T::RBrace | T::Semi | T::RBracket | T::LBrace)
            );
            if !begins || !matches!(&self.toks[start].t, T::Ident(w) if w == "impl") {
                continue;
            }
            let rest = self.toks[start..].iter();
            let head = rest
                .take_while(|t| !matches!(t.t, T::LBrace | T::Eof))
                .count();
            let mut p = self.part(start + 1, (start + head + 1).min(self.toks.len()));
            let Ok(Some((name, of))) = p.trait_of_functions() else {
                continue;
            };
            let is_first = !found.contains_key(&name);
            found.insert(name, of.filter(|_| is_first));
        }
        let found = found.into_iter();
        self.by_functions = found.filter_map(|(name, of)| Some((name, of?))).collect();
    }

    /// The name of the trait of an `impl .. for ..`, and what it says if that is for functions.
    fn trait_of_functions(&mut self) -> R<Option<(String, Option<OfFunctions>)>> {
        let open = self.pos;
        let names: Vec<String> = match *self.peek() == T::Lt {
            true => {
                let names = names_between(&self.toks, open).0.into_iter();
                names.map(str::to_string).collect()
            }
            false => Vec::new(),
        };
        self.generics()?;
        let Some(Ty::Named(name, args)) = self.ty()?.ty.get() else {
            return Ok(None);
        };
        if !self.eat(&T::For)? {
            return Ok(None);
        }
        let own = match self.peek() {
            T::Ident(own) if names.contains(own) => own.clone(),
            _ => return Ok(Some((name.to_string(), None))),
        };
        self.bump()?;
        for (param, bounds) in self.bounds_ahead()? {
            if let Some(is) = bounds.ty {
                self.aliases.insert(param, (vec![], is));
            }
        }
        let is = self.aliases.get(&own).map(|(_, is)| *is);
        let is = is.filter(|is| matches!(is, Ty::Fn(..)));
        let of = is.map(|is| OfFunctions { names, args, is });
        Ok(Some((name.to_string(), of)))
    }

    /// A parser for some of the tokens that knows the types of the file.
    fn part(&self, from: usize, to: usize) -> Parser {
        let mut toks = self.toks[from..to].to_vec();
        toks.extend(self.toks.last().cloned());
        let mut p = Parser::new(toks, self.file);
        p.aliases = self.aliases.clone();
        p.aliased_arrays = self.aliased_arrays.clone();
        p.counts = self.counts.clone();
        p.defaults = self.defaults.clone();
        p.beside = self.beside.clone();
        p
    }

    /// Reads `Name<A, B = C>` of every struct, enum, trait and `type`.
    pub(super) fn read_defaults(&mut self) {
        for i in 0..self.toks.len().saturating_sub(2) {
            let is_declared = match &self.toks[i].t {
                T::Struct | T::Enum => true,
                T::Ident(w) => w == "trait" || w == "type",
                _ => false,
            };
            let (T::Ident(name), T::Lt) = (&self.toks[i + 1].t, &self.toks[i + 2].t) else {
                continue;
            };
            let (end, has_default) = end_of_params(&self.toks, i + 2);
            if is_declared && has_default {
                let name = name.clone();
                if let Ok(found) = self.part(i + 3, end).defaults_of_params() {
                    self.defaults.insert(name, found);
                }
            }
        }
    }

    fn defaults_of_params(&mut self) -> R<Defaults> {
        let mut found = Defaults::default();
        while !matches!(self.peek(), T::Gt | T::Eof) {
            if self.skip_lifetime()? {
                self.eat(&T::Comma)?;
                continue;
            }
            self.eat(&T::Const)?;
            let (name, _, _) = self.ident("a type parameter")?;
            if self.eat(&T::Colon)? {
                self.bounds()?;
            }
            let is = match self.eat(&T::Assign)? {
                true => Some(match self.number_arg()? {
                    Some(number) => number,
                    None => habits::on_the_heap(habits::kept(self.type_value()?)),
                }),
                false => None,
            };
            found.names.push(name);
            found.types.push(is);
            if !self.eat(&T::Comma)? {
                break;
            }
        }
        Ok(found)
    }

    /// The type arguments with those that are not written.
    pub(super) fn with_defaults(&self, name: &str, mut args: Vec<Ty>) -> Vec<Ty> {
        let Some(known) = self.defaults.get(name) else {
            return args;
        };
        while let Some(Some(next)) = known.types.get(args.len()) {
            // `struct Pair<A, B = A>`
            let next = next.map(&mut |t| match t {
                Ty::Named(of, []) => {
                    let at = known.names.iter().position(|n| n == of)?;
                    args.get(at).copied()
                }
                _ => None,
            });
            args.push(next);
        }
        args
    }

    /// Where `type Id = u32;` stands in an `impl` or a `trait`: such a name is `Self::Id`.
    pub(super) fn types_of_impls(&self) -> Vec<usize> {
        let mut found = Vec::new();
        let mut open: Vec<bool> = Vec::new();
        let mut is_next = false;
        for (i, t) in self.toks.iter().enumerate() {
            let before = i.checked_sub(1).map(|at| &self.toks[at].t);
            match &t.t {
                T::Ident(w) if w == "impl" || w == "trait" => {
                    // `x: impl Fn()` begins nothing.
                    is_next |= matches!(
                        before,
                        None | Some(T::RBrace | T::Semi | T::RBracket | T::LBrace | T::Ident(_))
                    );
                }
                T::LBrace => open.push(std::mem::take(&mut is_next)),
                T::RBrace => {
                    open.pop();
                }
                T::Ident(w) if w == "type" && open.last() == Some(&true) => found.push(i),
                _ => {}
            }
        }
        found
    }

    /// Reads `type Id = u32;` of every `impl Trait for Name`.
    pub(super) fn read_given_types(&mut self) {
        let is_impl = |t: &Token| matches!(&t.t, T::Ident(w) if w == "impl");
        let starts: Vec<usize> = (0..self.toks.len())
            .filter(|i| is_impl(&self.toks[*i]))
            .collect();
        for start in starts {
            let Some(open) = (start..self.toks.len()).find(|k| self.toks[*k].t == T::LBrace) else {
                continue;
            };
            let has_type = |w: &[Token]| matches!((&w[0].t, &w[1].t, &w[2].t), (T::Ident(word), T::Ident(_), T::Assign) if word == "type");
            let close = closing(&self.toks, open);
            let is_of_trait = self.toks[start..open].iter().any(|t| t.t == T::For);
            if is_of_trait && self.toks[open..close].windows(3).any(has_type) {
                if let Ok(found) = self.part(start + 1, close).types_of_impl() {
                    self.given.extend(found);
                }
            }
        }
    }

    /// `<T> Trait for Name<T> { type A = B; .. }`, behind the `impl`.
    fn types_of_impl(&mut self) -> R<Vec<Given>> {
        let generics = self.generics()?.map_or(Vec::new(), |g| g.kids);
        self.ty()?;
        self.expect(T::For)?;
        let of = self.ty()?.ty.get().unwrap_or(Ty::Unit).target();
        let names: Vec<&'static str> = generics.iter().map(|g| intern(&g.val)).collect();
        let with_params = |ty: Ty| {
            ty.map(&mut |t| match t {
                Ty::Named(name, []) if names.contains(&name) => Some(Ty::Param(name)),
                _ => None,
            })
        };
        let of = with_params(of);
        let mut found = Vec::new();
        while !matches!(self.peek(), T::Eof) {
            if self.is_word("type") && matches!(self.peek2(), T::Ident(_)) {
                self.bump()?;
                let (name, _, _) = self.ident("a type name")?;
                if self.eat(&T::Assign)? {
                    if let Some(is) = self.kept_type()?.ty.get() {
                        let is = with_params(is);
                        let names = names.clone();
                        found.push(Given {
                            names,
                            of,
                            name,
                            is,
                        });
                    }
                }
                continue;
            }
            self.bump()?;
        }
        Ok(found)
    }

    /// The type `name` that `of` has for a trait: `T::Id` of a type parameter, or what the `impl`
    /// for the type says.
    pub(super) fn type_given(&self, of: Ty, name: &str) -> Ty {
        for given in self.given.iter().filter(|g| g.name == name) {
            let mut args = vec![None; given.names.len()];
            if given.of.fits(of, &given.names, &mut args) {
                let args: Option<Vec<Ty>> = args.into_iter().collect();
                // Whole numbers of all kinds go together there, but each kind has types of its own.
                let is_it = |args: &Vec<Ty>| given.of.subst(&given.names, args) == of;
                if let Some(args) = args.filter(is_it) {
                    return given.is.subst(&given.names, &args);
                }
            }
        }
        match of {
            Ty::Named(param, []) if !param.contains("::") && !self.is_type(param) => {
                Ty::named(&format!("{param}::{name}"))
            }
            _ => following(of, name),
        }
    }

    /// The type with each `<User as Entity>::Id` as what it is, once the type before the `::` is
    /// known.
    pub(super) fn with_given(&self, ty: Ty) -> Ty {
        if !ty.any(&mut |t| matches!(t, Ty::Named(name, [_]) if follows(name))) {
            return ty;
        }
        ty.map(&mut |t| match t {
            Ty::Named(name, [of]) if follows(name) => {
                Some(self.type_given(self.with_given(*of), &name[2..]))
            }
            _ => None,
        })
    }

    /// Whether the file declares a type of this name.
    fn is_type(&self, name: &str) -> bool {
        self.toks.windows(2).any(|w| {
            matches!(w[0].t, T::Struct | T::Enum) && matches!(&w[1].t, T::Ident(n) if n == name)
        })
    }

    /// `<E as Entity>::Id` or `<E>::Id` as a type.
    pub(super) fn type_of_trait(&mut self) -> R<Ty> {
        self.expect(T::Lt)?;
        let of = self.type_value()?;
        if self.is_word("as") {
            self.bump()?;
            self.bounds()?;
        }
        self.close_angle()?;
        self.expect(T::Colon)?;
        self.expect(T::Colon)?;
        let (name, _, _) = self.ident("the name of a type")?;
        Ok(match of {
            // Inside of a trait and of an `impl` it is `Self::Id`.
            Ty::Named(SELF, []) => self
                .aliased(&format!("{SELF}::{name}"), &[])
                .unwrap_or_else(|| Ty::named(&format!("{SELF}::{name}"))),
            of => self.type_given(of, &name),
        })
    }
}

/// What a file says about these, by name.
pub(super) type AllDefaults = HashMap<String, Defaults>;
