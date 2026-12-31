//! Values whose type is known only when the program runs: `dyn Shape`.
//!
//! Such a value is two words, the address of the value itself and that of a table which its
//! type has for the trait. One with an owner lies in a heap cell. For a `&dyn Shape` that is
//! made of a borrowed value the first word is the address where that one is, and a borrow of a
//! `dyn` is the address of the two words, as for any other value of more than one.
//!
//! The words of a table are the number of bytes the value takes, the function that frees what
//! it owns and the one that copies it, or 0 for a value that owns nothing, then one for `{}`
//! and one for `{:?}` if the trait says that its values can be written, and the functions of the
//! trait. A word with the address of code is what a function as a value points to, so a
//! function of the table is called like any other function in a variable. At the end are the
//! addresses of the tables that the type has for the traits which this one builds on.

use super::values::Place;
use super::{add, internal, Lowerer, R};
use crate::instance::{Glue, Instance};
use crate::ir::{Bin, Callee, Expr, Func, Stmt};
use crate::traits::{ANY, DEBUG, DISPLAY};
use crate::types::{intern, Ty};

/// Where the first words of a table are, in bytes.
const DROP: i64 = 8;
const CLONE: i64 = 16;
const FUNCTIONS: i64 = 24;

/// A word of a table.
pub(crate) enum Word {
    Number(i64),
    /// The address of the code of the function with this symbol.
    Code(String),
    /// The address of another table.
    Table(String),
}

/// The function that takes the place of one of the library where a handle can be a view, see
/// `views.gft`.
pub(super) fn of_views(name: &str) -> Option<&'static str> {
    Some(match name {
        "__clone_arc" => "__view_clone_arc",
        "__drop_arc" => "__view_drop_arc",
        "std::arc::strong_count" => "__view_strong_count",
        "std::arc::weak_count" => "__view_weak_count",
        "std::arc::ptr_eq" => "__view_ptr_eq",
        "std::arc::downgrade" => "__view_downgrade",
        "std::arc::try_unwrap" => "__view_try_unwrap",
        "std::arc::get_mut" => "__view_get_mut",
        "__clone_weak" => "__view_clone_weak",
        "__drop_weak" => "__view_drop_weak",
        "std::weak::upgrade" => "__view_upgrade",
        "std::weak::strong_count" => "__view_weak_strong_count",
        "std::refcell::borrow" => "__view_borrow",
        "std::refcell::borrow_mut" => "__view_borrow_mut",
        "std::refcell::try_borrow" => "__view_try_borrow",
        "std::refcell::try_borrow_mut" => "__view_try_borrow_mut",
        "std::refcell::replace" => "__view_replace",
        "__show_refcell" => "__view_show_refcell",
        "std::rwlock::read" => "__view_read",
        "std::rwlock::write" => "__view_write",
        "std::rwlock::try_read" => "__view_try_read",
        "std::rwlock::try_write" => "__view_try_write",
        "std::mutex::new" => "__view_mutex",
        "std::mutex::lock" => "__view_lock",
        "std::mutex::try_lock" => "__view_try_lock",
        "__drop_read_guard" => "__view_drop_read_guard",
        "__drop_write_guard" => "__view_drop_write_guard",
        "__drop_guard" => "__view_drop_guard",
        _ => return None,
    })
}

/// What stands for values that nobody can write.
fn unwritten(of: Ty) -> Expr {
    Expr::Text(match of {
        ANY => "Any { .. }".to_string(),
        of => of.name(),
    })
}

/// The number by which a value of a `dyn Any` says of what type it is.
pub(super) fn number_of(ty: Ty) -> i64 {
    let mut hash = crate::hash::Hasher::new();
    hash.write_str(&ty.name());
    hash.finish() as i64
}

impl Lowerer<'_> {
    // ---- making one -------------------------------------------------------

    pub(super) fn object_table(&mut self, ty: Ty, of: Ty) -> Expr {
        Expr::Table(self.need(Instance::Object(ty, of)))
    }

    /// The words of a value of type `ty` that becomes an `of`.
    pub(super) fn object(&mut self, mut values: Vec<Expr>, ty: Ty, of: Ty) -> R<Vec<Expr>> {
        if let (Ty::Dyn(..), [_, table]) = (ty, &mut values[..]) {
            *table = self.wider_table(table.clone(), ty, of)?;
            return Ok(values);
        }
        let cell = self.cell(values)?;
        Ok(vec![cell, self.object_table(ty, of)])
    }

    /// A handle of type `ty` as one of type `to`, which knows the value it leads to only by a
    /// trait. Both have a share in the same value, see `views.gft`.
    pub(super) fn known_by_trait(&mut self, values: Vec<Expr>, ty: Ty, to: Ty) -> R<Vec<Expr>> {
        let (Some((value, of)), Ty::Named(_, held)) = (ty.leads_as(to), ty) else {
            return internal(format!("a `{}` as a `{}`", ty.name(), to.name()));
        };
        let is_in_lock = held.first() != Some(&value);
        let end = self.need(Instance::Fn("__let_go_of_arc", held));
        let mut words = values;
        words.push(self.object_table(value, of));
        words.push(Expr::FnValue(end));
        words.push(Expr::Const(i64::from(is_in_lock)));
        Ok(vec![self.runtime("__view", words)])
    }

    /// Where the two words are for a value of type `ty` that is only lent as an `of`.
    pub(super) fn object_lent(&mut self, place: Place, ty: Ty, of: Ty) -> R<Place> {
        if let Ty::Dyn(..) = ty {
            let mut words = self.steady_place(place).words(2);
            words[1] = self.wider_table(words[1].clone(), ty, of)?;
            return self.boxed(words);
        }
        let place = match place {
            Place::Words(words) => self.boxed(words)?,
            place => place,
        };
        let table = self.object_table(ty, of);
        self.boxed(vec![place.address()?, table])
    }

    // ---- the table ----------------------------------------------------------

    /// The words of the table of `ty` for the trait `of`.
    pub(super) fn object_words(&mut self, ty: Ty, of: Ty) -> R<Vec<Word>> {
        let bytes = 8 * self.layouts.stride(ty)? as i64;
        let mut words = vec![Word::Number(bytes)];
        // Nothing can say in time that one of these values has no copy.
        let has_copy = self.types.without_copy(ty).is_none();
        for (glue, of_text) in [(Glue::Drop, "__drop_list"), (Glue::Clone, "__clone_text")] {
            words.push(match ty {
                Ty::String => Word::Code(self.need(Instance::Fn(of_text, &[]))),
                _ if !has_copy && matches!(glue, Glue::Clone) => {
                    Word::Code(self.need(Instance::Fn("__no_copy", &[])))
                }
                _ if self.layouts.is_owned(ty) => Word::Code(self.need(Instance::Glue(glue, ty))),
                _ => Word::Number(0),
            });
        }
        let types = self.types;
        for inside in self.shown_ways(of) {
            words.push(Word::Code(self.need(Instance::Glue(Glue::Say(inside), ty))));
        }
        if of == ANY {
            words.push(Word::Number(number_of(ty)));
        }
        for (by, method) in types.dispatched(of) {
            let Some((name, args)) = types.function_for_trait(ty, by, &method.name, &[]) else {
                return internal(format!("`{}` has no `{}`", ty.name(), method.name));
            };
            let is_taken = !matches!(method.sig.params.first(), Some(Ty::Ref(..)));
            words.push(Word::Code(match is_taken {
                true => self.need(Instance::Glue(Glue::Taken(name), ty)),
                false => self.symbol_of(name, args),
            }));
        }
        for wider in types.widened(of) {
            words.push(Word::Table(self.need(Instance::Object(ty, wider))));
        }
        Ok(words)
    }

    /// The table for a value that is a `from` already and becomes an `of`.
    fn wider_table(&mut self, table: Expr, from: Ty, of: Ty) -> R<Expr> {
        let types = self.types;
        let wider = types.widened(from);
        let Some(at) = wider.iter().position(|t| *t == of) else {
            return internal(format!("a `{}` as a `{}`", from.name(), of.name()));
        };
        let before = self.shown_ways(from).len() + types.dispatched(from).len() + at;
        Ok(table.load((FUNCTIONS + 8 * before as i64) as i32))
    }

    /// In which ways the values of a trait can be written: as part of another value or not.
    fn shown_ways(&self, of: Ty) -> Vec<bool> {
        let all = self.types.lineage(of);
        let ways = [(DISPLAY, false), (DEBUG, true)];
        let ways = ways.into_iter().filter(|(t, _)| all.contains(t));
        ways.map(|(_, inside)| inside).collect()
    }

    // ---- what is done with one ----------------------------------------------

    /// The address of the value and the table, from where the two words are.
    fn opened(&mut self, object: &Place) -> (Expr, Expr) {
        (self.steady(object.word(0)), self.steady(object.word(1)))
    }

    /// The word that stands for a value that is only looked at, see `Lowerer::borrowed`: one
    /// word is handed over itself.
    fn looked_into(&mut self, value: &Expr, table: &Expr) -> Expr {
        let word = self.word_local();
        self.set(word, value.clone());
        let is_word = Expr::bin(Bin::Eq, table.clone().load(0), Expr::Const(8));
        let read = vec![Stmt::Set(word, value.clone().load(0))];
        self.out.push(Stmt::If(is_word, read, Vec::new()));
        Expr::Get(word)
    }

    /// The function `at` bytes into a table, to be called.
    fn entry(&mut self, table: &Expr, at: i64) -> Callee {
        let local = self.word_local();
        self.set(local, add(table.clone(), at));
        Callee::Local(local)
    }

    pub(super) fn drop_object(&mut self, of: Ty, object: Expr) -> R<()> {
        let object = self.lent(object, of)?;
        let value = self.steady(object.word(0));
        let stmts = self.aside(|s| {
            let table = s.steady(object.word(1));
            let inner = s.aside(|s| {
                let word = s.looked_into(&value, &table);
                let free = s.entry(&table, DROP);
                s.out.push(Stmt::Do(Expr::Call(free, vec![word])));
                Ok(())
            })?;
            let owns = table.load(DROP as i32);
            s.out.push(Stmt::If(owns, inner, Vec::new()));
            let free = s.runtime("__free", vec![value.clone()]);
            s.out.push(Stmt::Do(free));
            Ok(())
        })?;
        self.out.push(Stmt::If(value, stmts, Vec::new()));
        Ok(())
    }

    pub(super) fn clone_object(&mut self, of: Ty, object: Expr) -> R<()> {
        let object = self.lent(object, of)?;
        let (value, table) = self.opened(&object);
        let bytes = self.steady(table.clone().load(0));
        let mut made = self.runtime("__alloc", vec![bytes.clone()]);
        self.hold(&mut made);
        let copy = self.runtime("__copy", vec![value.clone(), made.clone(), bytes.clone()]);
        let owned = self.aside(|s| {
            let function = s.entry(&table, CLONE);
            // A copy of more than one word is written to an address that is handed over.
            let word = Expr::Call(function.clone(), vec![value.clone().load(0)]);
            let one = vec![Stmt::Store {
                at: made.clone(),
                offset: 0,
                value: word,
            }];
            let several = Expr::Call(function, vec![value, made.clone()]);
            let is_word = Expr::bin(Bin::Eq, bytes, Expr::Const(8));
            s.out.push(Stmt::If(is_word, one, vec![Stmt::Do(several)]));
            Ok(())
        })?;
        let owns = table.clone().load(CLONE as i32);
        self.out.push(Stmt::If(owns, owned, vec![Stmt::Do(copy)]));
        self.give(vec![made, table])
    }

    /// Writes a value at the end of the string `out`. For a `dyn` its table knows how.
    pub(super) fn say_glue(&mut self, ty: Ty, inside: bool, out: Expr, word: Expr) -> R<()> {
        if !matches!(ty, Ty::Dyn(..)) {
            let more = self.shown(out, ty, word, inside)?;
            self.out.push(Stmt::Return(Some(more)));
            return Ok(());
        }
        let ways = self.shown_ways(ty);
        let at = ways.iter().position(|w| *w == inside);
        let more = match at.or((!ways.is_empty()).then_some(0)) {
            Some(at) => {
                let object = self.lent(word, ty)?;
                let (value, table) = self.opened(&object);
                let word = self.looked_into(&value, &table);
                let write = self.entry(&table, FUNCTIONS + 8 * at as i64);
                Expr::Call(write, vec![out, word])
            }
            None => self.runtime("__add", vec![out, unwritten(ty)]),
        };
        self.out.push(Stmt::Return(Some(more)));
        Ok(())
    }

    /// The parameters of a function with these types, by their words, and at the end the
    /// address for a result of several words.
    fn words_for(&mut self, types: &[Ty], ret: Ty) -> R<Vec<Vec<Expr>>> {
        let mut all = Vec::with_capacity(types.len() + 1);
        for ty in types {
            let width = match ty {
                Ty::Ref(..) => 1,
                ty => self.layouts.width(*ty)?,
            };
            all.push(self.word_locals(width).into_iter().map(Expr::Get).collect());
        }
        self.ret = ret;
        if self.layouts.width(ret)? > 1 {
            let at = self.word_local();
            self.ret_at = Some(at);
            all.push(vec![Expr::Get(at)]);
        }
        Ok(all)
    }

    /// Ends a function with what another one gives, which wrote it to the same address if it is
    /// more than one word.
    fn hand_on(&mut self, call: Expr) -> R<()> {
        let is_word = self.layouts.width(self.ret)? == 1;
        self.out.push(match is_word {
            true => Stmt::Return(Some(call)),
            false => Stmt::Do(call),
        });
        Ok(())
    }

    /// The function `name` of a trait for a `dyn`, which stands first among the type arguments
    /// `args`: the one in the table of the value.
    pub(super) fn dispatch(&mut self, name: &str, args: &[Ty], symbol: String) -> R<Func> {
        let types = self.types;
        let (Some((_, method)), Some(&of)) = (types.trait_function(name), args.first()) else {
            return internal(format!("no function `{name}` of a trait"));
        };
        let owner = name.rsplit_once("::").map_or(name, |(owner, _)| owner);
        let functions = types.dispatched(of);
        let is_it = |(t, m): &(Ty, &crate::traits::Method)| {
            matches!(t, Ty::Dyn(n, _) if *n == owner) && m.name == method.name
        };
        let Some(at) = functions.iter().position(is_it) else {
            return Err(format!(
                "`{name}` needs the type of a value, and is called for a `{}`, whose type is not known: a type parameter stands for that somewhere",
                of.name()
            ));
        };
        let sig = &method.sig;
        let fill = |t: &Ty| t.subst(&sig.generics, args);
        let params: Vec<Ty> = sig.params.iter().map(fill).collect();
        let mut words = self.words_for(&params, fill(&sig.ret))?;
        let all = words.concat();
        let first = words.remove(0);
        let object = match params[0] {
            Ty::Ref(..) => Place::at(first[0].clone()),
            _ => Place::Words(first),
        };
        let (mut value, table) = self.opened(&object);
        if let Ty::Ref(_, false) = params[0] {
            value = self.looked_into(&value, &table);
        }
        let at = self.shown_ways(of).len() + at;
        let function = self.entry(&table, FUNCTIONS + 8 * at as i64);
        words.insert(0, vec![value]);
        self.hand_on(Expr::Call(function, words.concat()))?;
        self.finished(symbol, all)
    }

    /// A function `name` that takes over its first parameter, for a value of type `ty` in a
    /// cell: takes the value out and frees the cell.
    pub(super) fn taken(&mut self, name: &'static str, ty: Ty, symbol: String) -> R<Func> {
        let types = self.types;
        let (owner, function) = name.rsplit_once("::").unwrap_or(("", name));
        let by = owner.trim_end_matches('>').split_once(" as ");
        let found = match by {
            Some((_, by)) => types.function_for_trait(ty, Ty::Dyn(intern(by), &[]), function, &[]),
            None => types.function_for(ty, function, &[]),
        };
        let (Some(sig), Some((name, args))) = (types.function(name), found) else {
            return internal(format!("no function `{name}`"));
        };
        let fill = |t: &Ty| t.subst(&sig.generics, args);
        // The cell comes in the place of the value.
        let mut params: Vec<Ty> = sig.params.iter().map(fill).collect();
        params[0] = Ty::I64;
        let mut words = self.words_for(&params, fill(&sig.ret))?;
        let all = words.concat();
        let cell = words[0][0].clone();
        let mut value = self.read(Place::at(cell.clone()), ty)?;
        for word in &mut value {
            self.hold(word);
        }
        let free = self.runtime("__free", vec![cell]);
        self.out.push(Stmt::Do(free));
        words[0] = value;
        let symbol_of = self.symbol_of(name, args);
        self.hand_on(Expr::call(&symbol_of, words.concat()))?;
        self.finished(symbol, all)
    }

    fn finished(&mut self, symbol: String, params: Vec<Expr>) -> R<Func> {
        let locals = params.into_iter().map(|p| match p {
            Expr::Get(l) => Ok(l),
            _ => internal("a parameter in no local"),
        });
        let locals = locals.collect::<R<Vec<_>>>()?;
        let title = symbol.clone();
        Ok(self.finish(symbol, title, locals))
    }

    // ---- which function is meant ----------------------------------------------

    /// The function a function of a trait is for the type that has the trait, with its type
    /// arguments. One for a `dyn` stays what it is.
    pub(super) fn meant(
        &self,
        name: &'static str,
        args: &'static [Ty],
    ) -> (&'static str, &'static [Ty]) {
        let Some((def, method)) = self.types.trait_function(name) else {
            return (name, args);
        };
        let rest = args.get(1 + def.generics.len()..).unwrap_or_default();
        match args.first() {
            None | Some(Ty::Dyn(..)) => (name, args),
            Some(ty) => {
                let owner = name.rsplit_once("::").map_or(name, |(owner, _)| owner);
                let of = Ty::Dyn(intern(owner), &[]);
                let found = self.types.function_for_trait(*ty, of, &method.name, rest);
                found.unwrap_or((name, args))
            }
        }
    }

    /// Stands for the comparison of two values of a `dyn`. The library has code for it that a
    /// program with such values never gets to; if one does, it ends there.
    pub(super) fn uncompared(&mut self, of: Ty) -> Expr {
        let why = format!("a `{}` cannot be compared", of.name());
        let mut words = vec![Expr::Text(why)];
        words.extend(self.blame_line(0));
        self.runtime("__panic", words)
    }
}
