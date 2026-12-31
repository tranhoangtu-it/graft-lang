//! Declarations: functions, structs, enums and constants.

use std::mem;

use crate::ast::{Kind, Node, NEVER};
use crate::defs::{last_part, DEBUG_TEXT};
use crate::lexer::{is_name, Comment, SyntaxError, T};

use super::handles::settle_stars;
use super::settle::settle_blocks;
use super::traits::{self, Bounds};
use super::{habits, operators, settle, targets, Parser, R};
use crate::traits::library_name;
use crate::types::{is_tuple, Ty, BUILTIN_TYPES, ERROR};

/// What stands before the body of a function.
pub(super) struct Header {
    start: u32,
    pub(super) name: String,
    pub(super) params: Node,
    pub(super) ret: Node,
    pub(super) effects: Node,
    pub(super) generics: Option<Node>,
    gives_array: bool,
}

/// What stands for a type of the program in the names of its functions. One of another module is
/// in brackets, since the function belongs to this one.
pub(super) fn owner_name(name: &str) -> String {
    match name.contains("::") {
        true => format!("<{name}>"),
        false => name.to_string(),
    }
}

/// Adds what `where` says about the type parameter `name`.
fn add_bounds(generics: &mut [Node], name: &str, bounds: Bounds) {
    if let Some(param) = generics.iter_mut().find(|p| p.val == name) {
        param.kids.extend(bounds.own());
    }
}

/// Words that start a declaration in other languages, with what to write here.
const FOREIGN: &[(&str, &str)] = &[
    (
        "use",
        "there are no imports: a function of module `json` is `json::name` everywhere",
    ),
    (
        "import",
        "there are no imports: a function of module `json` is `json::name` everywhere",
    ),
    (
        "mod",
        "a module is written `mod name { .. }`, or it is a file `name.gft` beside `main.gft`; what it declares is called `name::..` elsewhere",
    ),
    ("static", "write `const NAME: type = value;`; there are no global variables"),
    ("type", "there are no type aliases; declare a `struct` or an `enum`"),
    ("class", "declare a `struct` and plain functions that take it"),
    ("def", "a function starts with `fn`"),
    ("func", "a function starts with `fn`"),
    ("function", "a function starts with `fn`"),
];

impl Parser {
    /// The next item, or the functions of an `impl`.
    pub(super) fn items(&mut self) -> R<Vec<Node>> {
        if self.is_word("impl") {
            return self.functions_of_type();
        }
        Ok(vec![self.item()?])
    }

    /// `impl<T> Name<T> { fn .. }`: the functions belong to the type, as if each was written
    /// `fn Name::f<T>(..)`. So do those of `impl Trait for Name<T> { .. }`.
    fn functions_of_type(&mut self) -> R<Vec<Node>> {
        let above = self.take_spaced_comments();
        let around = self.loose.len();
        self.bump()?;
        // What a type parameter stands for here is over with the `impl`.
        let aliases = self.aliases.clone();
        let mut generics = self.generics()?.map_or(Vec::new(), |g| g.kids);
        let mut ty = self.ty()?;
        let mut of_trait = "";
        let mut made_of = None;
        let mut changes = false;
        let mut trait_args: &[Ty] = &[];
        let mut operand = None;
        let mut in_box = false;
        if *self.peek() == T::For {
            if let Some(Ty::Named(name, args)) = ty.ty.get() {
                of_trait = name.rsplit("::").next().unwrap_or(name);
                made_of = args.first().copied().filter(|_| of_trait == "From");
                trait_args = args;
            }
            self.known_trait(of_trait)?;
            self.bump()?;
            in_box = match self.peek() {
                T::Ident(w) => matches!(last_part(w), "Box" | "Rc") && *self.peek2() == T::Lt,
                T::Amp => true,
                _ => false,
            };
            ty = self.ty()?;
            // `impl IntoIterator for &Grid`
            if let (Some(Ty::Ref(of, mutable)), "IntoIterator") = (ty.ty.get(), of_trait) {
                ty.ty.set(*of);
                changes = mutable;
            }
            operand = trait_args.first().copied();
        }
        for (name, mut bounds) in self.bounds_ahead()? {
            match bounds.ty.take().filter(|_| !bounds.converts) {
                // `where F: Fn(i64) -> bool` says what `F` is, also before it.
                Some(is) => {
                    generics.retain(|p| p.val != name);
                    let known = |t: Ty| matches!(t, Ty::Named(n, []) if n == name).then_some(is);
                    let meant = |t: Ty| t.map(&mut |t| known(t));
                    if let Some(of) = ty.ty.get() {
                        ty.ty.set(meant(of));
                    }
                    made_of = made_of.map(meant);
                    operand = operand.map(meant);
                    trait_args =
                        Ty::leak_all(&trait_args.iter().map(|t| meant(*t)).collect::<Vec<_>>());
                    self.aliases.insert(name, (vec![], is));
                }
                None => add_bounds(&mut generics, &name, bounds),
            }
        }
        self.skip_where()?;
        let is_param = |name: &str| generics.iter().any(|g| g.val == name);
        let of = ty.ty.get().unwrap_or(Ty::Unit);
        // `impl Add for &Matrix`: the function looks at its operands.
        let named = match operators::operator(of_trait) {
            Some(_) => of.target(),
            None if in_box => of.target(),
            None => of,
        };
        // What is written for every type is a function that takes any.
        let owner = match (library_name(named), named) {
            (Some(name), _) => name,
            (_, Ty::Named(name, _)) if is_param(name) => String::new(),
            (_, Ty::Named(name, _) | Ty::Dyn(name, _)) if !is_tuple(name) => owner_name(name),
            _ => {
                let msg = format!(
                    "an `impl` is for a type with a name, not for a `{}`; put the value into a struct, as in `struct Name({0});`",
                    of.name()
                );
                return self.err("E0002", msg);
            }
        };
        self.expect(T::LBrace)?;
        let names: Vec<String> = generics.iter().map(|g| g.val.clone()).collect();
        let is_generic = |name: &str| names.iter().any(|g| g == name);
        self.of_type = Some((of, generics));
        let mut items = Vec::new();
        let is_own_trait = self.beside.traits.iter().any(|t| t == of_trait);
        self.in_hash = of_trait == "Hash" && !is_own_trait;
        if of_trait == "DerefMut" {
            // What `impl Deref` says.
            if let Some(of) = self.elements.get(&format!("*{owner}")).copied() {
                let own = "Self::Target".to_string();
                self.aliases.insert(own, (vec![], of));
            }
        }
        let format = crate::defs::FORMATS.iter().find(|(of, ..)| *of == of_trait);
        self.shows_as = format
            .filter(|_| !is_own_trait)
            .map(|(_, own, hand)| (*own, *hand));
        self.shows = matches!(of_trait, "Display" | "Debug") || self.shows_as.is_some();
        self.shows_debug = of_trait == "Debug";
        // `IndexMut` gives a place in what `Index` has the type of.
        if let Some(of) = self.elements.get(&owner).filter(|_| of_trait == "IndexMut") {
            let of = *of;
            self.aliases
                .insert("Self::Output".to_string(), (vec![], of));
        }
        while !matches!(self.peek(), T::RBrace | T::Eof) {
            // `type Output = Name;`
            if self.is_word("type") {
                self.bump()?;
                let (own, _, _) = self.ident("a type name")?;
                self.expect(T::Assign)?;
                let is = match self.list_of_any_length()? {
                    Some(list) => list,
                    None => self.kept_type()?.ty.get().unwrap_or(of),
                };
                self.expect(T::Semi)?;
                if of_trait == "Deref" {
                    self.elements.insert(format!("*{owner}"), is);
                }
                // What a loop goes through is a list, whatever gives its values in Rust.
                let item = self.aliases.get("Self::Item").map(|(_, ty)| *ty);
                let is = match (is, item) {
                    (Ty::Named("deque", [elem]), _) if own == "IntoIter" => Ty::Vec(elem),
                    (_, Some(item)) if own == "IntoIter" => Ty::Vec(item.leak()),
                    (is, _) => is,
                };
                if of_trait == "Index" {
                    self.elements.insert(owner.clone(), is);
                }
                self.aliases.insert(format!("Self::{own}"), (vec![], is));
                // What was said inside of it goes to the next function.
                let said = mem::take(&mut self.loose).into_iter().map(|text| Comment {
                    text,
                    spaced: false,
                    trails: false,
                });
                self.toks[self.pos].comments.splice(0..0, said);
                continue;
            }
            let f = self.item()?;
            if !matches!(f.kind, Kind::Fn | Kind::Const) {
                let msg = "an `impl` holds nothing but functions and constants".to_string();
                return self.err("E0002", msg);
            }
            items.push(f);
        }
        self.shows = false;
        self.shows_debug = false;
        self.shows_as = None;
        if std::mem::take(&mut self.in_hash) {
            items = items.into_iter().map(super::hashing::fed).collect();
        }
        if of_trait == "Hasher" && !is_own_trait {
            items = self.of_hasher(&owner, of, items)?;
        }
        if of_trait == "Debug" && !items.iter().any(|f| f.val == DEBUG_TEXT) {
            let msg = "`Debug` asks for `fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result`";
            return self.err("E0002", msg.to_string());
        }
        let is_end = |f: &Node| f.val == "drop" && f.kids[0].kids.len() == 1;
        if of_trait != "Drop" && items.iter().any(|f| f.kind == Kind::Fn && is_end(f)) {
            let msg = "a function `drop` that takes nothing but `self` runs when a value goes away, and stands in `impl Drop for Name`; give this one another name";
            return self.err("E0009", msg.to_string());
        }
        // `impl<'a> Sum<&'a Money> for Money` beside `impl Sum for Money`: a list says neither.
        if matches!(of_trait, "Sum" | "Product") && operand.is_none_or(|t| t.target() == of) {
            let own = format!("{owner}::{of_trait}");
            if self.totals.contains(&own) {
                items.clear();
            }
            self.totals.push(own);
        }
        if of_trait.is_empty() {
            let derives = |f: &&Node| f.kind == Kind::Fn && self.derives(&owner, &f.val);
            if let Some(f) = items.iter().find(derives) {
                let msg = format!(
                    "`{0}` has a `{1}` that `derive` makes, and this one beside it is another function in Rust; here there would be this one alone, for operators and `sort` as well, so give it another name",
                    owner, f.val
                );
                return Err(SyntaxError {
                    code: "E0009",
                    msg,
                    start: f.span.start,
                    end: f.span.end,
                });
            }
        }
        // `impl Shape for Box<dyn Shape>`, `impl<T: Shape> Shape for &T`
        let has_it = match of.target() {
            Ty::Dyn(name, _) => last_part(name) == of_trait,
            Ty::Named(name, []) => is_generic(name),
            _ => false,
        };
        if let Some(given) = self.traits.get(of_trait).filter(|_| in_box && has_it) {
            let wants: Vec<String> = given.names().map(str::to_string).collect();
            super::same_type::of_box(&items, &wants)?;
            items.clear();
            self.of_type = None;
            self.aliases = aliases;
            self.expect(T::RBrace)?;
            return Ok(items);
        }
        items.extend(self.functions_given(of_trait, trait_args, &items)?);
        if let Some(from) = made_of {
            items = self.made_from(&owner, from, items)?;
        }
        if of_trait == "Deref" && !is_own_trait {
            items = self.leading(&owner, items);
        }
        if of_trait == "IntoIterator" {
            items = self.gone_through(&owner, changes, items)?;
        }
        items = self.of_operator(&owner, named, (of_trait, operand), items)?;
        items = self.by_argument(&owner, of, (of_trait, operand), items)?;
        let of = last_part(owner.trim_matches(['<', '>'])).to_string();
        let is_own_trait = self.traits.contains_key(of_trait);
        for item in items.iter_mut().filter(|_| !owner.is_empty()) {
            // Only a trait of the program has a function that others have as well.
            let is_one_of_many = is_own_trait && self.is_several(&of, &item.val);
            item.val = match is_one_of_many {
                true => super::several::for_trait(&owner, of_trait, &item.val),
                false => format!("{owner}::{}", item.val),
            };
        }
        self.of_type = None;
        self.aliases = aliases;
        self.expect(T::RBrace)?;
        if let Some(first) = items.first_mut() {
            // Those between the words before the first function as well.
            let inside = self.loose.drain(around.min(self.loose.len())..);
            first.comments.splice(0..0, above.into_iter().chain(inside));
        }
        Ok(items)
    }

    /// Whether the type `of` has a function called `own` by what stands in its `derive`.
    fn derives(&self, of: &str, own: &str) -> bool {
        let by: &[&str] = match own {
            "eq" => &["PartialEq"],
            "cmp" => &["Ord", "PartialOrd"],
            "partial_cmp" => &["PartialOrd"],
            _ => return false,
        };
        let mut all = self.derived.iter();
        all.any(|(ty, derived)| ty == of && by.contains(&derived.as_str()))
    }

    /// Whether a type of the file has several functions of a name.
    fn is_several(&self, of: &str, own: &str) -> bool {
        // `impl Named for Vec<T>`
        let is_it = |name: &str| name == of || name.to_lowercase() == of.to_lowercase();
        let mut all = self.several.iter();
        !self.several.is_empty() && all.any(|(name, function)| function == own && is_it(name))
    }

    pub(super) fn item(&mut self) -> R<Node> {
        let above = self.take_spaced_comments();
        self.gather(above, Self::bare_item)
    }

    fn bare_item(&mut self) -> R<Node> {
        while *self.peek() == T::Hash {
            self.attribute()?;
        }
        // Everything is visible everywhere, so `pub` and `pub(crate)` say nothing.
        self.skip_visibility()?;
        // What is never changed is a constant.
        if self.is_word("static") && matches!(self.peek2(), T::Ident(_) | T::Mut) {
            return self.static_item();
        }
        // `const fn` can be called like any other.
        if (*self.peek() == T::Const || self.is_word("unsafe")) && *self.peek2() == T::Fn {
            self.bump()?;
        }
        match self.peek() {
            T::Fn => self.fn_item(),
            T::Struct => self.with_own_types(Self::struct_item),
            T::Enum => self.with_own_types(Self::enum_item),
            // Any function can run when it is asked for the value of a constant.
            T::Const if *self.peek2() == T::Fn => {
                self.bump()?;
                self.fn_item()
            }
            T::Const => self.const_item(),
            T::Ident(w) if w == "trait" => self.trait_item(),
            T::Ident(w) if w == "type" && matches!(self.peek2(), T::Ident(_)) => {
                // One that stands for a type was left out; this one has a mistake of its own.
                self.bump()?;
                self.alias()?;
                let msg = "a name for a type stands beside the declarations of a file";
                self.err("E0002", msg.to_string())
            }
            other => {
                let hint = match other {
                    T::Ident(w) => FOREIGN.iter().find(|(f, _)| f == w).map(|(_, h)| *h),
                    _ => None,
                };
                let msg = match hint {
                    Some(h) => h.to_string(),
                    None => format!(
                        "expected `fn`, `struct`, `enum` or `const`, found {}",
                        other.describe()
                    ),
                };
                self.err("E0002", msg)
            }
        }
    }

    /// `pub`, `pub(crate)`, `pub(in crate::shapes)`: everything is visible everywhere.
    pub(super) fn skip_visibility(&mut self) -> R<()> {
        if self.is_word("pub") && self.peek2() != &T::Eof {
            self.bump()?;
            // The type of a field can be a tuple.
            let is_place = matches!(self.peek2(), T::In)
                || matches!(self.peek2(), T::Ident(w) if matches!(w.as_str(), "crate" | "super" | "self"));
            if *self.peek() == T::LParen && is_place {
                self.bump()?;
                self.eat(&T::In)?;
                self.path("`crate`")?;
                self.expect(T::RParen)?;
            }
        }
        Ok(())
    }

    /// Reads an item whose type parameters can stand for a type, as in `F: Fn(i64) -> bool`, which
    /// they do no longer behind it.
    fn with_own_types(&mut self, read: impl FnOnce(&mut Self) -> R<Node>) -> R<Node> {
        let aliases = self.aliases.clone();
        let item = read(self);
        self.aliases = aliases;
        item
    }

    /// `#[derive(..)]` and others that ask for what is so anyway. They are left out.
    pub(super) fn attribute(&mut self) -> R<()> {
        self.bump()?;
        self.eat(&T::Bang)?;
        self.expect(T::LBracket)?;
        // `#[default]` before a variant, which `enum_item` looks for.
        let is_empty = ["derive", "inline", "allow", "must_use", "warn", "default"]
            .iter()
            .any(|w| self.is_word(w));
        if !is_empty {
            return self.err(
                "E0002",
                "this attribute has no meaning here, so it could not be done what it asks for; a test is a function whose name starts with `test_`"
                    .to_string(),
            );
        }
        let mut open = 1;
        while open > 0 {
            match self.bump()?.0 {
                T::Ident(w) if w == "Default" => self.starts = true,
                T::Ident(w) if w == "PartialOrd" => self.ordered = true,
                T::LBracket => open += 1,
                T::RBracket => open -= 1,
                T::Eof => return self.expect(T::RBracket).map(|_| ()),
                _ => {}
            }
        }
        Ok(())
    }

    /// `<T, U: Shape>` after the name of an item. A bound such as `T: Ord` is accepted and
    /// left out: every type can be compared, ordered, cloned, hashed and printed.
    pub(super) fn generics(&mut self) -> R<Option<Node>> {
        let start = self.cur().start;
        if !self.eat(&T::Lt)? {
            return Ok(None);
        }
        let mut params = Vec::new();
        while *self.peek() != T::Gt {
            if self.skip_lifetime()? {
                if !self.eat(&T::Comma)? {
                    break;
                }
                continue;
            }
            if *self.peek() == T::Const {
                params.push(self.number_param()?);
                if self.eat(&T::Assign)? && self.number_arg()?.is_none() {
                    self.type_value()?;
                }
                if !self.eat(&T::Comma)? {
                    break;
                }
                continue;
            }
            let (name, s, e) = self.ident("a type parameter")?;
            let is = match self.eat(&T::Colon)? {
                true => self.bounds()?,
                false => Bounds::default(),
            };
            if is.converts {
                self.converted.push(name.clone());
            }
            // What it is when nothing is written was read before.
            if self.eat(&T::Assign)? {
                self.type_value()?;
            }
            // `E: Error` says no more than that there is a text for it.
            match is.ty.filter(|t| *t != ERROR) {
                // `F: Fn(i64) -> bool` says what `F` is.
                Some(ty) => {
                    if is.is_iterator {
                        self.iterators.push(name.clone());
                    }
                    self.told_here.push(name.clone());
                    self.aliases.insert(name, (vec![], ty));
                }
                None => {
                    // It hides a `type` of the file with this name.
                    self.aliases.remove(&name);
                    let param = Node::new(Kind::TypeParam, name, is.own());
                    params.push(param.at(self.span(s, e)));
                }
            }
            if !self.eat(&T::Comma)? {
                break;
            }
        }
        let (_, end) = self.expect(T::Gt)?;
        if params.is_empty() {
            return Ok(None);
        }
        Ok(Some(
            Node::new(Kind::Generics, "", params).at(self.span(start, end)),
        ))
    }

    /// `fn name<T>(a: A, b: B) -> C uses io`, without what it does.
    pub(super) fn header(&mut self) -> R<Header> {
        let (start, _) = self.expect(T::Fn)?;
        let (name, _, _) = self.function_name()?;
        // `collect(node, &mut out)` without a dot is the function of the program alone.
        if self.of_type.is_some() && habits::is_taken(&name) {
            let msg = format!("a function cannot be called `{name}`: `x.{name}()` is read as `x`");
            return self.err("E0009", msg);
        }
        let of_type = self.of_type.as_ref().map(|(_, all)| all.clone());
        let mut generics = of_type.unwrap_or_default();
        let count = generics.len();
        self.converted.clear();
        self.told_here.clear();
        self.iterators.clear();
        self.taken_from.clear();
        let written = self.generics()?;
        let mut at = self.span(start, start);
        if let Some(g) = written {
            at = if count == 0 { g.span } else { at };
            generics.extend(g.kids);
        }
        for (name, mut bounds) in self.bounds_ahead()? {
            // `K: Borrow<Q>`: a text is of one type here, and so is what is lent.
            if let Some(Ty::Named(of, [])) = bounds.seen_as.take() {
                if generics.iter().skip(count).any(|p| p.val == of) {
                    generics.retain(|p| p.val != of);
                    let key = Ty::named(&name);
                    self.aliases.insert(of.to_string(), (vec![], key));
                }
            }
            if let Some(ty) = bounds.ty.take() {
                if bounds.is_iterator {
                    self.iterators.push(name.clone());
                }
                generics.retain(|p| p.val != name);
                if bounds.converts {
                    self.converted.push(name.clone());
                }
                self.told_here.push(name.clone());
                self.aliases.insert(name, (vec![], ty));
                continue;
            }
            add_bounds(&mut generics, &name, bounds);
        }
        let told = std::mem::take(&mut self.told_here);
        // `I: IntoIterator<Item = S>, S: Into<String>`: the second one says what the first is.
        for name in &told {
            let known = self.aliases.clone();
            if let Some((_, ty)) = self.aliases.get_mut(name) {
                *ty = ty.map(&mut |t| match t {
                    Ty::Named(of, []) if of != name && told.iter().any(|n| n == of) => {
                        known.get(of).map(|(_, ty)| habits::kept(*ty))
                    }
                    _ => None,
                });
            }
        }
        self.hashers.clear();
        self.any_ranges.clear();
        // Those that `x: impl Shape` stands for are added to them.
        self.anonymous = Some(generics);
        self.expect(T::LParen)?;
        let pstart = self.cur().start;
        let mut params = Vec::new();
        let mut lengths = Vec::new();
        let close = self.list(&T::RParen, |p| {
            p.named_lengths.clear();
            p.written = None;
            let param = p.param()?;
            p.note_written(&param.val);
            params.push(param);
            lengths.push(mem::take(&mut p.named_lengths));
            Ok(())
        })?;
        let params = Node::new(Kind::Params, "", params).at(self.span(pstart, close - 1));
        let mut generics = self.anonymous.take().unwrap_or_default();
        let own = params.kids.first().filter(|p| p.val == "self");
        if matches!(own.and_then(|p| p.kids[0].ty.get()), Some(Ty::Ref(_, true))) {
            self.changers.push(last_part(&name).to_string());
        }
        for p in &params.kids {
            self.note_reader(&p.val, p.kids[0].ty.get(), &generics);
        }
        self.arrays.clear();
        self.written = None;
        let is_iterator = |t: &crate::lexer::Token| matches!(&t.t, T::Ident(w) if w.rsplit("::").next() == Some("Iterator"));
        let mut given = self.toks[self.pos..].iter();
        self.gives_iterator = *self.peek() == T::Arrow
            && given
                .by_ref()
                .take_while(|t| !matches!(t.t, T::LBrace | T::Semi | T::Eof))
                .any(is_iterator);
        let ret = if self.eat(&T::Arrow)? {
            // `-> std::slice::Iter<T>`: what the iterators of lists and texts give is a list.
            let is_iterator = matches!(self.peek(), T::Ident(w) if habits::is_iterator(w));
            let is_lent = *self.peek() == T::Amp;
            let ty = match self.peek() {
                T::Bang => {
                    let (_, start, end) = self.bump()?;
                    let never = Node::new(Kind::Type, NEVER, vec![]).at(self.span(start, end));
                    never.ty.set(Ty::Unit);
                    never
                }
                _ => self.kept_type()?,
            };
            let known = ty.ty.get().filter(|_| is_lent);
            let is_counted =
                |t: &Ty| matches!(t, Ty::Named(n, _) if self.counted.iter().any(|c| c == n));
            if let Some(fixed) = known.filter(|t| t.is_fixed() || is_counted(t)) {
                let place = Ty::Ref(fixed.leak(), true);
                let place_type = Node::new(Kind::Type, place.name(), vec![]).at(ty.span);
                place_type.ty.set(place);
                place_type
            } else if let (true, Some(Ty::Named("deque", [elem]))) = (is_iterator, ty.ty.get()) {
                let list = Node::new(Kind::Type, Ty::Vec(elem).name(), vec![]).at(ty.span);
                list.ty.set(Ty::Vec(elem));
                list
            } else {
                ty
            }
        } else {
            let p = self.last_end;
            let unit = Node::new(Kind::Type, "unit", vec![]).at(self.span(p, p));
            unit.ty.set(crate::types::Ty::Unit);
            unit
        };
        let gives_array = matches!(self.written, Some(Ty::Arr(..)));
        let effects = self.effects()?;
        self.skip_where()?;
        self.asked = Self::ask_lengths(&mut generics, count, [&params, &ret], &lengths);
        let generics =
            (!generics.is_empty()).then(|| Node::new(Kind::Generics, "", generics).at(at));
        Ok(Header {
            start,
            name,
            params,
            ret,
            effects,
            generics,
            gives_array,
        })
    }

    fn fn_item(&mut self) -> R<Node> {
        let aliases = self.aliases.clone();
        let Header {
            start,
            name,
            params,
            ret,
            effects,
            generics,
            gives_array,
        } = self.header()?;
        self.tails = false;
        self.returned = ret.ty.get();
        self.seen_as_bytes.clear();
        let mut lengths = mem::take(&mut self.arrays);
        lengths.reverse();
        self.default_for = (!lengths.is_empty()).then(|| habits::DefaultFor {
            whole: if gives_array {
                lengths.clone()
            } else {
                Vec::new()
            },
            all: lengths,
            lambdas: self.lambdas,
        });
        let apart = mem::take(&mut self.apart);
        let asked = mem::take(&mut self.asked);
        let gives_iterator = mem::take(&mut self.gives_iterator);
        self.chains.clear();
        let mut params = params;
        let mut own = self.own_targets(&params);
        own.extend(self.own_iterators(&mut params));
        let mut body = self.block()?;
        body.kids.splice(0..0, own);
        if let Some(last) = body.kids.last().filter(|_| gives_iterator) {
            self.not_too_early(last)?;
        }
        for number in asked.into_iter().rev() {
            if body
                .kids
                .iter()
                .any(|s| super::lengths::mentions(s, &number.val))
            {
                body.kids.insert(0, number);
            }
        }
        self.taken_apart_first(&mut body, apart, &mut params);
        self.returned = None;
        self.default_for = None;
        self.aliases = aliases;
        let end = body.span.end;
        Self::lend_streams(&mut params, generics.as_ref(), &body);
        if !self.shows && matches!(ret.ty.get(), Some(Ty::Named("result", [Ty::Unit, _]))) {
            super::streams::gives_outcome(&mut body, true);
        }
        let mut kids = vec![params, ret, effects, body];
        kids.extend(generics);
        let mut f = Node::new(Kind::Fn, name, kids).at(self.span(start, end));
        if self.shows && f.val == "fmt" {
            let name = match self.shows_as {
                Some((own, _)) => own,
                None if self.shows_debug => DEBUG_TEXT,
                None => "to_string",
            };
            traits::as_text(&mut f, name);
            self.tails = true;
        }
        // One of a module is read like that too when it is read without its module.
        if self.tails || f.val == "main" || f.val.starts_with("main__") {
            if self.beside.ends {
                super::stmts::note_lasts(&mut f.kids[3]);
            }
            settle_blocks(&mut f);
        }
        if std::mem::take(&mut self.has_stars) && !self.beside.leads {
            settle_stars(&mut f);
        }
        Ok(f)
    }

    /// The name of a function or a constant, or of one that belongs to a type: `Name::f`.
    pub(super) fn function_name(&mut self) -> R<(String, u32, u32)> {
        let is_of_type = |w: &str| {
            let parts: Vec<&str> = w.split("::").collect();
            matches!(parts.as_slice(), [ty, f]
                if ty.starts_with(|c: char| c.is_ascii_uppercase()) && is_name(f))
        };
        match self.peek() {
            T::Ident(w) if is_of_type(w) => self.path("a function name"),
            T::Lt => {
                self.name_of_type(true)?;
                self.path("a function name")
            }
            _ => self.ident("a function name"),
        }
    }

    /// `<vec>::total`, `<Circle as Shape>::area` and the like as one name. The trait says no more
    /// than the type, unless that has several functions of the name, see `several.rs`.
    pub(super) fn name_of_type(&mut self, is_declared: bool) -> R<()> {
        let (start, _) = self.expect(T::Lt)?;
        let of = match (self.peek(), self.peek2()) {
            // `<fn>::check`, a function for functions.
            (T::Fn, T::Gt) => {
                self.bump()?;
                crate::traits::FUNCTION.to_string()
            }
            // `vec` alone is no type.
            (T::Ident(w), T::Gt) if BUILTIN_TYPES.contains(&w.as_str()) => {
                let name = format!("<{w}>");
                self.bump()?;
                name
            }
            _ => {
                let ty = self.type_value()?;
                match (library_name(ty), ty) {
                    (Some(name), _) => name,
                    (_, Ty::Named(name, _) | Ty::Dyn(name, _)) => owner_name(name),
                    _ => return self.err("E0002", format!("`{}` has no functions", ty.name())),
                }
            }
        };
        let mut by_trait = None;
        let mut trait_name = String::new();
        if self.is_word("as") {
            self.bump()?;
            let of = |w: &str| matches!(crate::defs::last_part(w), "From" | "TryFrom" | "FromStr");
            by_trait = Some(matches!(self.peek(), T::Ident(w) if of(w)));
            if let T::Ident(w) = self.peek() {
                trait_name.clone_from(w);
            }
            self.bounds()?;
        }
        self.close_angle()?;
        self.expect(T::Colon)?;
        self.expect(T::Colon)?;
        let function = match self.peek() {
            T::Ident(w) => w.clone(),
            other => {
                let msg = format!("expected a function name, found {}", other.describe());
                return self.err("E0002", msg);
            }
        };
        // `<u8>::try_from(x)` and `<u8 as TryFrom<i32>>::try_from(x)` are `u8::try_from(x)`, unless
        // the program has a function of that name.
        let is_of_rust = by_trait.unwrap_or_else(|| !self.beside.says.contains(&function));
        let plain = of.strip_prefix('<').and_then(|of| of.strip_suffix('>'));
        let plain = plain.filter(|_| is_of_rust && super::said::belongs_to_numbers(&function));
        // `<u32>::from(x)` for an `impl From<Rgb> for u32` of the program.
        let is_told = by_trait.is_some() && !self.beside.makes.contains(&of);
        let plain = plain.filter(|_| function != "from" || is_told);
        let is_number = |of: &&str| Ty::parse(of).is_some_and(|t| t.is_scalar() || t.is_wide());
        let of = plain.filter(is_number).unwrap_or(&of);
        let is_kept = is_declared || self.beside.by_trait.contains(&function);
        let name = match is_kept && !self.is_of_library(&trait_name) {
            true => super::several::for_trait(of, last_part(&trait_name), &function),
            false => format!("{of}::{function}"),
        };
        let token = &mut self.toks[self.pos];
        token.t = T::Ident(name);
        token.start = start;
        Ok(())
    }

    /// `self`, `&self`, `&mut self` or `mut self` in an `impl`.
    fn own_param(&mut self) -> R<Option<Node>> {
        let Some((of, _)) = self.of_type else {
            return Ok(None);
        };
        let at = |i: usize| self.toks.get(self.pos + i).map(|t| &t.t);
        let is_self = |i: usize| matches!(at(i), Some(T::Ident(w)) if w == "self");
        let is_label = |i: usize| matches!(at(i), Some(T::Label(_)));
        let skip = usize::from(is_label(1));
        let (count, kind, ty) = match self.peek() {
            T::Amp if is_self(1 + skip) => (2 + skip, Kind::Param, Ty::Ref(of.leak(), false)),
            T::Amp if at(1 + skip) == Some(&T::Mut) && is_self(2 + skip) => {
                (3 + skip, Kind::Param, Ty::Ref(of.leak(), true))
            }
            T::Mut if is_self(1) && at(2) != Some(&T::Colon) => (2, Kind::ParamMut, of),
            _ if is_self(0) && at(1) != Some(&T::Colon) => (1, Kind::Param, of),
            _ => return Ok(None),
        };
        let start = self.cur().start;
        for _ in 0..count {
            self.bump()?;
        }
        let span = self.span(start, self.last_end);
        // A function is handed over as it is.
        let ty = match ty {
            Ty::Ref(of @ Ty::Fn(..), false) => *of,
            ty => ty,
        };
        let node = Node::new(Kind::Type, ty.name(), vec![]).at(span);
        node.ty.set(ty);
        Ok(Some(Node::new(kind, "self", vec![node]).at(span)))
    }

    /// `name: type`, a parameter or a field.
    pub(super) fn param(&mut self) -> R<Node> {
        if let Some(own) = self.own_param()? {
            return Ok(own);
        }
        // As the canonical text has it: `self: &Name`.
        let is_own = self.is_word("self") && *self.peek2() == T::Colon
            || *self.peek() == T::Mut && matches!(self.peek2(), T::Ident(w) if w == "self");
        if self.is_word("self") && !is_own
            || (*self.peek() == T::Amp && matches!(self.peek2(), T::Ident(w) if w == "self"))
        {
            return self.err(
                "E0002",
                "there is no `self`; name the parameter and give its type, as in `p: &Point`"
                    .to_string(),
            );
        }
        if let Some(whole) = self.taken_apart_param()? {
            return Ok(whole);
        }
        let mutable = self.eat(&T::Mut)?;
        let (name, s, _) = match is_own {
            true => self.path("a parameter name")?,
            false => self.ident("a parameter name")?,
        };
        self.expect(T::Colon)?;
        let is_converted = self.is_converted();
        self.of_iterator = false;
        let mut t = self.type_node(|ty| match ty {
            Ty::Arr(..) => habits::on_the_heap(ty),
            ty => ty,
        })?;
        let number = t.ty.get().filter(|ty| ty.is_whole() || ty.is_wide());
        if let Some(number) = number.filter(|_| is_converted) {
            t.val = crate::defs::converted(number);
        }
        if let Some(ty) = self.handed(&name, t.ty.get(), mutable) {
            t = Node::new(Kind::Type, ty.name(), vec![]).at(t.span);
            t.ty.set(ty);
        }
        let e = t.span.end;
        self.note_param(&name, t.ty.get());
        // What is lent is changed or not as its type says.
        let lent =
            t.ty.get()
                .filter(|t| matches!(t, Ty::Ref(..) | Ty::Slice(..)));
        if let Some(ty) = lent.filter(|_| mutable) {
            let (name, span) = (name.clone(), self.span(s, e));
            self.retargeted.push(targets::Own { name, ty, span });
        }
        let kind = match mutable && lent.is_none() {
            true => Kind::ParamMut,
            false => Kind::Param,
        };
        Ok(Node::new(kind, name, vec![t]).at(self.span(s, e)))
    }

    /// Whether the type that comes next is what a value is turned into: `impl Into<i64>`, or a
    /// type parameter that was declared so. It says nothing about the value then.
    fn is_converted(&self) -> bool {
        let after = |i: usize| self.toks.get(self.pos + i).map(|t| &t.t);
        match (after(0), after(1)) {
            (Some(T::Ident(first)), Some(T::Ident(of))) if first == "impl" => {
                crate::defs::last_part(of) == "Into"
            }
            (Some(T::Ident(name)), Some(T::Comma | T::RParen)) => self.converted.contains(name),
            _ => false,
        }
    }

    /// `fn Name::default() -> Name { value }`
    fn start_with(&mut self, name: &str, value: Node) {
        let span = value.span;
        let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
        let ret = new(Kind::Type, name, vec![]);
        ret.ty.set(Ty::with_args(name, &[]));
        let parts = vec![
            new(Kind::Params, "", vec![]),
            ret,
            new(Kind::Effects, "", vec![]),
            new(Kind::Block, "", vec![value]),
        ];
        let mut f = new(Kind::Fn, &format!("{name}::default"), parts);
        settle(&mut f);
        self.hoisted.push(f);
    }

    /// The same for a struct with arrays, which start with as many elements as they have.
    fn start_with_arrays(&mut self, name: &str, fields: &[Node], lengths: &[(String, u32)]) {
        let Some(span) = fields.first().map(|f| f.span) else {
            return;
        };
        let new = |kind: Kind, val: &str, kids: Vec<Node>| Node::new(kind, val, kids).at(span);
        let given = fields.iter().map(|f| {
            let empty = new(Kind::Call, "empty", vec![]);
            let of_field = lengths.iter().filter(|(field, _)| *field == f.val);
            let value = of_field.fold(empty, |value, (_, count)| {
                let count = new(Kind::Int, &count.to_string(), vec![]);
                new(Kind::ArrayRepeat, "", vec![value, count])
            });
            new(Kind::FieldInit, &f.val, vec![value])
        });
        let whole = new(Kind::StructLit, name, given.collect());
        self.start_with(name, whole);
    }

    fn field(&mut self) -> R<Node> {
        let (name, s, _) = self.ident("a field name")?;
        self.expect(T::Colon)?;
        let start = self.cur().start;
        let written = self.type_value()?;
        let exact = self.written.unwrap_or(written);
        self.note_written(&format!(".{name}"));
        // The innermost one is made first.
        let lengths = super::entries::lengths(exact).into_iter();
        self.lengths
            .extend(lengths.map(|count| (name.clone(), count)));
        let ty = habits::on_the_heap(habits::kept(written));
        let e = self.last_end;
        let t = Node::new(Kind::Type, ty.name(), vec![]).at(self.span(start, e));
        t.ty.set(ty);
        Ok(Node::new(Kind::Param, name, vec![t]).at(self.span(s, e)))
    }

    pub(super) fn effects(&mut self) -> R<Node> {
        let start = self.cur().start;
        let mut kids = Vec::new();
        // Everywhere else it is a name like any other.
        if self.is_word("uses") {
            self.bump()?;
            loop {
                let (name, s, e) = self.ident("an effect name")?;
                kids.push(Node::new(Kind::Effect, name, vec![]).at(self.span(s, e)));
                if !self.eat(&T::Comma)? {
                    break;
                }
            }
        }
        let end = self.last_end.max(start);
        Ok(Node::new(Kind::Effects, "", kids).at(self.span(start, end)))
    }

    /// The members of a struct or an enum between braces, each with the comments
    /// above it.
    fn members(
        &mut self,
        what: &str,
        mut member: impl FnMut(&mut Self) -> R<Node>,
    ) -> R<(Vec<Node>, Vec<String>, u32)> {
        self.expect(T::LBrace)?;
        let mut members = Vec::new();
        while *self.peek() != T::RBrace {
            if *self.peek() == T::Eof {
                return self.err(
                    "E0002",
                    format!("expected `}}` to close the {what}, found end of input"),
                );
            }
            let mut goes_on = false;
            members.push(self.commented(|p| {
                while *p.peek() == T::Hash {
                    let is_first = matches!(&p.toks[(p.pos + 2).min(p.toks.len() - 1)].t, T::Ident(w) if w == "default");
                    p.attribute()?;
                    if is_first {
                        p.first_variant = p.toks[p.pos].t.clone();
                    }
                }
                p.skip_visibility()?;
                let m = member(p)?;
                goes_on = p.eat(&T::Comma)?;
                Ok(m)
            })?);
            if !goes_on {
                break;
            }
        }
        let end_comments = self.take_comments();
        let (_, end) = self.expect(T::RBrace)?;
        Ok((members, end_comments, end))
    }

    /// The name of a new type.
    fn type_name(&mut self, what: &str) -> R<String> {
        let (name, start, end) = self.ident(what)?;
        if !habits::TYPES.contains(&name.as_str()) {
            return Ok(name);
        }
        Err(SyntaxError {
            code: "E0009",
            msg: format!("`{name}` is what a type of the library is called in Rust, and is read as that; choose another name"),
            start,
            end,
        })
    }

    /// The type parameters of a struct or an enum, without those whose bound says what they are,
    /// between `<` and `>` or behind `where`.
    fn generics_of_type(&mut self) -> R<Option<Node>> {
        let mut generics = self.generics()?;
        for (name, bounds) in self.bounds_ahead()? {
            let is_function = |ty: &Ty| matches!(ty, Ty::Fn(..) | Ty::Named("once", _));
            let Some(is) = bounds.ty.filter(is_function) else {
                continue;
            };
            if let Some(all) = &mut generics {
                all.kids.retain(|p| p.val != name);
            }
            self.aliases.insert(name, (vec![], is));
        }
        let generics = generics.filter(|all| !all.kids.is_empty());
        Ok(generics.map(traits::without_bounds))
    }

    /// `struct Name<T> { field: type, .. }`; the fields are `Param` nodes.
    fn struct_item(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::Struct)?;
        let name = self.type_name("a struct name")?;
        let generics = self.generics_of_type()?;
        self.skip_where()?;
        self.ordered = false;
        if matches!(self.peek(), T::LParen | T::Semi) {
            return self.numbered_struct(name, generics, start);
        }
        let starts = mem::take(&mut self.starts);
        self.lengths.clear();
        let mut named = Vec::new();
        let (mut kids, end_comments, end) = self.members("struct", |p| {
            p.named_lengths.clear();
            p.has_unknown_length = false;
            let field = p.field()?;
            p.note_array_of(&name, &field.val);
            named.push(mem::take(&mut p.named_lengths));
            Ok(field)
        })?;
        if let Some(generics) = &generics {
            self.keep_lengths(&name, generics, &kids, &named);
        }
        let lengths = mem::take(&mut self.lengths);
        // One with itself inside, as in a tree, starts with what its fields start with.
        let is_own = |t: Ty| matches!(t, Ty::Named(own, _) if own == name);
        let has_itself = kids.iter().any(|field| {
            let ty = field.kids.first().and_then(|t| t.ty.get());
            ty.is_some_and(|t| t.any(&mut |t| is_own(t)))
        });
        if starts && (!lengths.is_empty() || has_itself) && generics.is_none() {
            self.start_with_arrays(&name, &kids, &lengths);
        }
        kids.extend(generics);
        Ok(Node::new(Kind::Struct, name, kids)
            .at(self.span(start, end))
            .with_end_comments(end_comments))
    }

    /// `struct Name(type, ..);`, whose values have no names. It is an enum with one variant
    /// of the same name, and is written and taken apart like that.
    fn numbered_struct(&mut self, name: String, generics: Option<Node>, start: u32) -> R<Node> {
        let mut types = Vec::new();
        let mut all_lengths = Vec::new();
        if self.eat(&T::LParen)? {
            self.list(&T::RParen, |p| {
                p.skip_visibility()?;
                p.written = None;
                let ty = p.kept_type()?;
                let exact = p.written.take().or(ty.ty.get());
                all_lengths.push(exact.map(super::entries::lengths).unwrap_or_default());
                types.push(ty);
                Ok(())
            })?;
        }
        self.skip_where()?;
        let (_, end) = self.expect(T::Semi)?;
        let span = self.span(start, end);
        if mem::take(&mut self.starts) && generics.is_none() && !types.is_empty() {
            // `#[derive(Default)] struct Names(Vec<String>);`
            let new = |kind, val: &str, kids| Node::new(kind, val, kids).at(span);
            // An array starts with as many elements as it has, the innermost one first.
            let start = |lengths: Vec<u32>| {
                let empty = new(Kind::Call, "empty", vec![]);
                lengths.into_iter().fold(empty, |value, count| {
                    let count = new(Kind::Int, &count.to_string(), vec![]);
                    new(Kind::ArrayRepeat, "", vec![value, count])
                })
            };
            let parts = all_lengths.into_iter().map(start).collect();
            self.start_with(&name, Node::new(Kind::Call, name.clone(), parts).at(span));
        }
        let mut kids = vec![Node::new(Kind::Variant, name.clone(), types).at(span)];
        kids.extend(generics);
        Ok(Node::new(Kind::Enum, name, kids).at(span))
    }

    /// `enum Name<T> { Plain, WithValues(type, ..), .. }`
    fn enum_item(&mut self) -> R<Node> {
        let (start, _) = self.expect(T::Enum)?;
        let name = self.type_name("an enum name")?;
        let generics = self.generics_of_type()?;
        self.skip_where()?;
        self.starts = false;
        self.first_variant = T::Eof;
        self.numbers.clear();
        let is_ordered = mem::take(&mut self.ordered);
        let (mut kids, end_comments, end) = self.members("enum", Self::variant)?;
        self.with_numbers(&name, is_ordered, self.span(start, end));
        if let T::Ident(first) = mem::replace(&mut self.first_variant, T::Eof) {
            let value = Node::new(Kind::Var, format!("{name}::{first}"), vec![]);
            self.start_with(&name, value.at(self.span(start, end)));
        }
        kids.extend(generics);
        Ok(Node::new(Kind::Enum, name, kids)
            .at(self.span(start, end))
            .with_end_comments(end_comments))
    }

    pub(super) fn variant(&mut self) -> R<Node> {
        let (name, start, mut end) = self.ident("a variant name")?;
        let mut types = Vec::new();
        if self.eat(&T::LBrace)? {
            end = self.list(&T::RBrace, |p| {
                types.push(p.field()?);
                Ok(())
            })?;
        }
        if self.eat(&T::LParen)? {
            end = self.list(&T::RParen, |p| {
                types.push(p.kept_type()?);
                Ok(())
            })?;
        }
        let number = match self.eat(&T::Assign)? {
            true => Some(self.expr(0)?),
            false => None,
        };
        self.numbers.push((name.clone(), number));
        Ok(Node::new(Kind::Variant, name, types).at(self.span(start, end)))
    }

    /// `const NAME: type = value;`
    fn const_item(&mut self) -> R<Node> {
        let (_, start, _) = self.bump()?;
        let (name, _, _) = self.function_name()?;
        let generics = match *self.peek() == T::Lt {
            true => self.generics()?.map_or(Vec::new(), |g| g.kids),
            false => self.types_of_constant(&name),
        };
        self.expect(T::Colon)?;
        let ty = self.type_node(super::statics::kept_type)?;
        self.constant(start, name, ty, generics)
    }
}
