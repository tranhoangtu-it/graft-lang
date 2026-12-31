//! Recursive-descent parser. An item is given up at its first syntax error, and the
//! next one that starts a line is read again: one precise error for each, and none that
//! only follows from another.

mod any;
mod as_str;
mod bounds;
mod by_argument;
mod by_trait;
mod changes;
mod conversions;
mod debug;
mod elements;
mod entries;
mod exit_code;
mod exprs;
mod far;
mod far_names;
mod flat;
mod habits;
mod handed;
mod handles;
mod hashing;
mod imports;
mod inner;
mod items;
mod late;
mod leads;
mod lengths;
mod locals;
mod looked_at_last;
mod macros;
mod maps;
mod marks;
mod modules;
mod nested;
mod numbered;
mod opened;
mod operators;
mod own_constants;
mod own_functions;
mod own_names;
mod patterns;
mod said;
mod same_type;
mod scopes;
mod self_calls;
mod settle;
mod several;
mod sockets;
mod statics;
mod stmts;
mod streams;
mod targets;
mod thread_locals;
mod traits;
mod type_params;
mod types;
mod within;

use std::collections::{HashMap, HashSet};
use std::mem;
use std::sync::Arc;

use crate::ast::{Category, Kind, Node, Span, EMPTY_LINE};
use crate::inherent::is_of_numbers;
use crate::lexer::{lex, lex_all, Comment, SyntaxError, Token, T};
use crate::types::{Ty, MAX_TUPLE};

pub(crate) use changes::is_for_part;
pub(crate) use conversions::CHANGED;
pub(crate) use elements::{BY_KEYS, ONLY_THERE};
pub(crate) use entries::made_entry;
pub(crate) use exprs::{binary_strength, UNARY};
pub(crate) use far_names::FarNames;
pub(crate) use lengths::{number_of, number_type, CONST};
pub(crate) use nested::modules_in;
pub(crate) use numbered::NUMBER;
pub use settle::{settle, settle_beside};
pub(crate) use within::compared;

type R<X> = Result<X, SyntaxError>;

static EOF_TOKEN: T = T::Eof;

/// Words that are no names although they are not keywords everywhere.
const RESERVED: [&str; 7] = ["as", "loop", "self", "async", "await", "yield", "move"];

/// What to say about a tuple of `count` values.
fn tuple_size(count: usize) -> String {
    format!("a tuple has from 2 to {MAX_TUPLE} values, not {count}; more are better kept in a struct, where they have names")
}

/// Limits that keep every recursive walk (checker, codegen, printer) well inside
/// the stack, so absurd input yields a diagnostic instead of a crash.
const MAX_DEPTH: u32 = 200;
const MAX_HEIGHT: u32 = 5000;

#[derive(Debug)]
pub struct ParsedFile {
    pub items: Vec<Node>,
    /// Comments after the last item.
    pub end_comments: Vec<String>,
    /// Which parts of the text are calls of macros, if it was one with macros that was parsed.
    pub(crate) written: Option<Box<crate::macros::Written>>,
}

/// What the declarations of a file say about how the rest of it is read. Text that is read
/// apart from its file, such as one function, needs to be told.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Beside {
    /// There is a function `next`, so that not every value with one is a list.
    pub next: bool,
    /// The functions that take types, which can be written at a call.
    pub typed: Vec<String>,

    /// There is a function `iter`, which `x.iter()` can call.
    pub iter: bool,
    /// A type has a function `drop`, so when a value goes away can matter.
    pub ends: bool,
    /// A type has a `clone` that does more than to copy, so it matters where one is made.
    pub copies: bool,
    /// Those that the file has are known to do nothing else.
    pub plain_copies: bool,
    /// A type has a function such as `add_assign`, so `x = x + y` need not be `x += y`.
    pub assigns: bool,
    /// One of them takes a number, so the same goes for `x = x * 2`.
    pub assigns_number: bool,
    /// There is a map somewhere, so that a loop can be one over its entries.
    pub maps: bool,
    /// Functions called `max` or like it, which need not be those of a list.
    pub elements: Vec<String>,
    /// Functions called `get`, `parse` or `pad`, which need not give what those of Rust do.
    pub gives: Vec<String>,
    /// Functions called `lines` or like it, which then don't read the input.
    pub of_input: Vec<String>,
    /// Types that bear the name of one of Rust's iterators.
    pub types: Vec<String>,
    /// The traits, which can have the name of one of Rust's too.
    pub traits: Vec<String>,
    /// Functions of the program such as `as_str`, which say nothing for other values, and those
    /// that bear the name of one of Rust's numbers, such as `try_from`.
    pub says: Vec<String>,
    /// Types of the library that a value of the program becomes by its `From`: `<u32>`.
    pub makes: Vec<String>,
    /// Functions that a trait asks for and that a number has by itself, such as `sin`.
    pub of_numbers: Vec<String>,
    /// Functions that some type has more than once, see `several.rs`.
    pub by_trait: Vec<String>,
    /// A type has a function `deref`, so a `*` can stand for what it leads to, see `leads.rs`.
    pub leads: bool,
    /// There is a `*` that was kept, see `handles.rs`. A function that is read apart from its
    /// file does not show why.
    pub stars: bool,
    /// The text is of the library. `usize` is the kind of what it counts there, where it is a
    /// `u64` in a program, and a small `some` or `err` is always the variant: one of its
    /// functions is read alone as well, and has to be what it is in its file.
    pub library: bool,
    /// What other files declare and pass on, if a `use` needs it.
    pub(crate) names: Arc<FarNames>,
    /// The constants whose value a function works out, and those of them that a type with type
    /// parameters has one of for each of its types, see `own_constants.rs`.
    pub statics: Vec<String>,
    /// The types that have a function or a constant more than once, each with its name, see
    /// `several.rs`.
    pub several: Vec<(String, String)>,
    pub typed_statics: Vec<String>,
}

/// Names of types of Rust that stand for something else unless a file declares them.
const LIKE_RUST: [&str; 18] = [
    "Arc",
    "Cell",
    "Mutex",
    "Rc",
    "RefCell",
    "RwLock",
    "Weak",
    "Entry",
    "OccupiedEntry",
    "VacantEntry",
    "Iter",
    "IntoIter",
    "Chars",
    "Lines",
    "Peekable",
    "Error",
    "Range",
    "RangeInclusive",
];

impl Beside {
    /// What the files of a project say to each other: their texts, each with its module.
    pub(crate) fn of_files<'t>(files: impl Iterator<Item = (&'t str, &'t str)> + Clone) -> Beside {
        let texts = files.clone().map(|(text, _)| text);
        Beside {
            names: Arc::new(FarNames::of(files)),
            ends: texts.clone().any(|text| text.contains("Drop for ")),
            copies: texts.clone().any(|text| text.contains("Clone for ")),
            leads: texts
                .clone()
                .any(|text| text.contains("Deref for ") || text.contains("::deref")),
            assigns: texts.clone().any(|text| text.contains("_assign(")),
            assigns_number: texts.clone().any(operators::says_number_assigned),
            maps: texts
                .clone()
                .any(|t| maps::MATTERS_FOR.iter().any(|f| t.contains(f)))
                && texts.clone().any(maps::may_say_map),
            by_trait: texts
                .flat_map(several::named_by_trait)
                .map(str::to_string)
                .collect(),
            ..Beside::default()
        }
    }

    /// What the items of a project say.
    pub(crate) fn of(items: &[Node]) -> Beside {
        let mut beside = Beside::default();
        items.iter().for_each(|i| beside.add(i));
        if items.iter().any(|i| i.val.ends_with("::clone")) && counts_copies(items) {
            (beside.ends, beside.copies) = (true, true);
        }
        beside
    }

    pub(crate) fn add(&mut self, item: &Node) {
        let own = crate::defs::last_part(&item.val);
        self.several.extend(several::of_item(&item.val));
        if item.val.contains(" as ") && !self.by_trait.iter().any(|f| f == own) {
            self.by_trait.push(own.to_string());
            self.by_trait.sort();
        }
        self.stars = self.stars || handles::has_star(item);
        self.maps = self.maps || maps::has_map(item);
        match item.kind {
            Kind::Fn if crate::ast::is_static(item) => {
                self.statics.push(item.val.clone());
                if !crate::ast::type_params(item).is_empty() {
                    self.typed_statics.push(item.val.clone());
                }
            }
            Kind::Fn => {
                self.next |= own == "next";
                if own == "deref" {
                    self.has_lead();
                }
                if !crate::ast::type_params(item).is_empty() {
                    self.typed.push(own.to_string());
                }

                self.iter |= own == "iter";
                self.ends |= own == "drop";
                self.assigns |= own.contains("_assign");
                self.assigns_number |= operators::takes_number_assigned(item);
                self.has_function(own);
                self.says(own);
                let owner = crate::defs::own_part(&item.val).strip_suffix(own);
                let owner = owner.filter(|o| o.starts_with('<') && own.starts_with("from_"));
                self.has_made(owner.map(|o| o.trim_end_matches(':').to_string()));
            }
            Kind::Struct | Kind::Enum => self.declares(own),
            Kind::Trait => {
                self.declares_trait(own);
                let functions = item.kids.iter().filter(|k| k.kind == Kind::Fn);
                functions.for_each(|f| self.asks_for(&f.val));
            }
            _ => {}
        }
    }

    fn asks_for(&mut self, function: &str) {
        if is_of_numbers(function) && !self.of_numbers.iter().any(|f| f == function) {
            self.of_numbers.push(function.to_string());
            self.of_numbers.sort();
        }
    }

    fn has_function(&mut self, own: &str) {
        if habits::gives_option_in_rust(own) && !self.elements.iter().any(|e| e == own) {
            self.elements.push(own.to_string());
        }
        if flat::looks_at(own) && !self.gives.iter().any(|e| e == own) {
            self.gives.push(own.to_string());
            self.gives.sort();
        }
        if traits::OF_INPUT.contains(&own) && !self.of_input.iter().any(|e| e == own) {
            self.of_input.push(own.to_string());
        }
    }

    /// Something leads to another value, so `x.as_str()` can say which of the two is meant.
    fn has_lead(&mut self) {
        self.leads = true;
        self.says("as_str");
        self.says("as_slice");
    }

    fn has_made(&mut self, types: impl IntoIterator<Item = String>) {
        for of in types {
            if !self.makes.contains(&of) {
                self.makes.push(of);
                self.makes.sort();
            }
        }
    }

    fn says(&mut self, own: &str) {
        let is_known = habits::is_own_too(own) || said::belongs_to_numbers(own);
        if is_known && !self.says.iter().any(|s| s == own) {
            self.says.push(own.to_string());
            self.says.sort();
        }
    }

    fn declares_trait(&mut self, name: &str) {
        if !self.traits.iter().any(|t| t == name) {
            self.traits.push(name.to_string());
            self.traits.sort();
        }
    }

    fn declares(&mut self, name: &str) {
        if LIKE_RUST.contains(&name) && !self.types.iter().any(|t| t == name) {
            self.types.push(name.to_string());
            self.types.sort();
        }
    }
}

/// Whether a type has a `clone` that does more than to copy.
fn counts_copies(items: &[Node]) -> bool {
    crate::defs::signatures(items).has_copiers()
}

/// Parses a file of the root module.
pub fn parse_file(src: &str, file: u32) -> R<ParsedFile> {
    parse_in(src, file, "")
}

/// Parses a file of the library, or one function of it.
pub(crate) fn parse_library(src: &str, file: u32) -> R<ParsedFile> {
    let beside = Beside {
        library: true,
        ..Beside::default()
    };
    parse_with(src, file, "", beside, false).map_err(|mut errors| errors.swap_remove(0))
}

/// Parses a file whose items are in `module`: each bears its full name.
pub fn parse_in(src: &str, file: u32, module: &str) -> R<ParsedFile> {
    parse_all(src, file, module).map_err(|mut errors| errors.swap_remove(0))
}

/// Parses an item in its canonical form that stands beside other declarations.
pub(crate) fn parse_beside(src: &str, module: &str, beside: &Beside) -> R<ParsedFile> {
    parse_with(src, 0, module, beside.clone(), true).map_err(|mut errors| errors.swap_remove(0))
}

/// Most syntax errors reported for one file.
const MAX_ERRORS: usize = 20;

/// Like `parse_in`, with the errors of all items.
pub(crate) fn parse_all(
    src: &str,
    file: u32,
    module: &str,
) -> Result<ParsedFile, Vec<SyntaxError>> {
    parse_with(src, file, module, Beside::default(), false)
}

/// The same for one of several files. `beside` is what the others say.
pub(crate) fn parse_one_of(
    src: &str,
    file: u32,
    module: &str,
    beside: &Beside,
) -> Result<ParsedFile, Vec<SyntaxError>> {
    parse_with(src, file, module, beside.clone(), false)
}

/// The same for one of several files, some of which have macros: the texts of `others`.
pub(crate) fn parse_among(
    src: &str,
    file: u32,
    module: &str,
    beside: &Beside,
    others: &[&str],
) -> Result<ParsedFile, Vec<SyntaxError>> {
    parse_with_macros(src, file, module, beside.clone(), others, false)
}

fn parse_with(
    src: &str,
    file: u32,
    module: &str,
    beside: Beside,
    is_alone: bool,
) -> Result<ParsedFile, Vec<SyntaxError>> {
    parse_with_macros(src, file, module, beside, &[], is_alone)
}

fn parse_with_macros(
    src: &str,
    file: u32,
    module: &str,
    beside: Beside,
    others: &[&str],
    is_alone: bool,
) -> Result<ParsedFile, Vec<SyntaxError>> {
    if !beside.library {
        if let Some(alone) = crate::macros::alone(src, others).map_err(|e| vec![e])? {
            let mut parsed = parse_written(&alone.text, file, module, beside, is_alone)
                .map_err(|all| all.into_iter().map(|e| alone.error(e)).collect::<Vec<_>>())?;
            parsed.written = Some(alone.take_back(&mut parsed.items));
            return Ok(parsed);
        }
    }
    parse_written(src, file, module, beside, is_alone)
}

/// Parses a text in which no macro of the program is left.
fn parse_written(
    src: &str,
    file: u32,
    module: &str,
    beside: Beside,
    is_alone: bool,
) -> Result<ParsedFile, Vec<SyntaxError>> {
    let mut errors = Vec::new();
    let mut toks = lex_all(src, &mut errors);
    let mut modules = None;
    // The library is written in the canonical form, and its functions are read one by one.
    if errors.is_empty() && !beside.library {
        (modules, errors) = read_as_rust(&mut toks, module, &beside.names, is_alone);
        // `use shapes::area;` beside a variable `area`: that takes a closer look.
        if !errors.is_empty() && modules.is_none() && !is_alone {
            let mut again = lex_all(src, &mut Vec::new());
            without_pointers(&mut again);
            thread_locals::as_statics(&mut again);
            let found = modules::unwrap(&mut again, module, &beside.names, true);
            if let Ok(inside) = nested::flatten(&mut again, module, &found.tests, &beside.names) {
                errors = finish_reading(&mut again);
                (toks, modules) = (again, Some(inside));
            }
        }
    }
    let mut gives_itself = Vec::new();
    if errors.is_empty() && !beside.library {
        match any::take_out(&mut toks) {
            Ok(names) => gives_itself = names,
            Err(wrong) => errors.push(wrong),
        }
    }
    if !errors.is_empty() {
        errors.truncate(MAX_ERRORS);
        return Err(errors);
    }
    let around = beside.clone();
    let has_own = !beside.library && own_names::mark(&mut toks);
    let mut p = Parser::new(toks, file);
    p.gives_itself = gives_itself;
    p.asks_types = src.contains("TypeId");
    p.asks_for_kinds = !beside.library && crate::lexer::asks_for_kinds(src);
    p.keeps_stars = beside.stars;
    p.counts_owners = src.contains("strong_count");
    p.beside = beside;
    p.in_module = !module.is_empty();
    p.look_ahead();
    if !p.beside.library {
        p.acting = late::acting(&p.toks);
    }
    let mut items = Vec::new();
    while *p.peek() != T::Eof {
        let mut at = 0;
        let item = p.skip_imports().and_then(|()| match p.peek() {
            T::Eof => Ok(Vec::new()),
            _ => {
                at = p.cur().start;
                p.items()
            }
        });
        match item {
            Ok(all) => {
                let inner = mem::take(&mut p.hoisted);
                let inner = inner.into_iter().map(|i| (i.span.start, i));
                let all = all.into_iter().map(|i| (at, i)).chain(inner);
                let all = all.map(|(at, i)| match &modules {
                    Some(modules) => modules.place(i, at),
                    None => i,
                });
                items.extend(all.map(|i| {
                    let mut item = in_module(i, module);
                    settle::settle_effects(&mut item);
                    item
                }));
            }
            Err(mut e) => {
                if let Some(modules) = &modules {
                    modules.unmark_error(&mut e);
                }
                errors.push(e);
                if errors.len() == MAX_ERRORS {
                    break;
                }
                p.next_item(src);
            }
        }
    }
    if !errors.is_empty() {
        if has_own {
            own_names::unmark(&mut errors);
        }
        return Err(errors);
    }
    p.without_superseded(&mut items, module);
    if has_own {
        own_names::tell_apart(&mut items).map_err(|e| vec![e])?;
    }
    // Whether a `clone` that was written by hand does more than to copy shows when all is read.
    if p.beside.copies && !around.copies && !counts_copies(&items) {
        let beside = Beside {
            plain_copies: true,
            ..around
        };
        return parse_written(src, file, module, beside, is_alone);
    }
    same_type::one_for_texts(&mut items);
    if module.is_empty() {
        exit_code::started(&mut items);
    }
    own_constants::follow(&mut items, &p.beside.statics);
    number_lines(src, &items);
    let mut end_comments = p.take_spaced_comments();
    if end_comments.last().is_some_and(|c| c == EMPTY_LINE) {
        end_comments.pop();
    }
    Ok(ParsedFile {
        items,
        end_comments,
        written: None,
    })
}

/// Brings what only Rust writes, such as modules and imports, into the form that is read here.
/// Takes what declares nothing here out of the way.
fn without_pointers(toks: &mut [Token]) {
    // `*const T` declares nothing.
    for at in 1..toks.len().saturating_sub(1) {
        let is_pointer = toks[at].t == T::Const && toks[at - 1].t == T::Star;
        if is_pointer && matches!(toks[at + 1].t, T::Ident(_)) {
            toks[at].t = T::Mut;
        }
    }
}

/// The modules inside of the file `module` are what is left to do for its items.
fn read_as_rust(
    toks: &mut Vec<Token>,
    module: &str,
    others: &Arc<FarNames>,
    is_alone: bool,
) -> (Option<nested::Modules>, Vec<SyntaxError>) {
    without_pointers(toks);
    let errors = thread_locals::as_statics(toks);
    if !errors.is_empty() {
        return (None, errors);
    }
    let found = modules::unwrap(toks, module, others, false);
    let mut inside = None;
    // Without its file nobody can tell what a path of an item leads to; it stays as it is.
    if found.has_modules && !is_alone {
        // The names of functions are told from those of macros before they say their module.
        own_functions::rename(toks);
        match nested::flatten(toks, module, &found.tests, others) {
            Ok(modules) => inside = Some(modules),
            Err(errors) => return (None, errors),
        }
    }
    (inside, finish_reading(toks))
}

/// What is left to do when the modules and the tests are out of the way.
fn finish_reading(toks: &mut Vec<Token>) -> Vec<SyntaxError> {
    let errors = imports::bring_in(toks);
    if errors.is_empty() {
        inner::tell_apart(toks);
        own_functions::rename(toks);
        handles::share(toks);
    }
    errors
}

/// The item with the full name it has in `module`.
pub(crate) fn in_module(mut item: Node, module: &str) -> Node {
    if !module.is_empty() {
        item.val = format!("{module}::{}", item.val);
    }
    item
}

/// Notes in every node the line it starts on, from 1.
pub(crate) fn number_lines(src: &str, items: &[Node]) {
    struct Lines {
        /// Offset of the end of every line.
        ends: Vec<u32>,
        /// Lines that end before the last node looked at.
        before: usize,
    }
    impl Lines {
        fn visit(&mut self, n: &Node) {
            let start = n.span.start;
            // Nodes come nearly in the order of the text, so the line is close by.
            while self.ends.get(self.before).is_some_and(|&e| e < start) {
                self.before += 1;
            }
            while self.before > 0 && self.ends[self.before - 1] >= start {
                self.before -= 1;
            }
            n.line.set(self.before as u32 + 1);
            for k in &n.kids {
                self.visit(k);
            }
        }
    }
    let ends = src
        .bytes()
        .enumerate()
        .filter(|(_, b)| *b == b'\n')
        .map(|(i, _)| i as u32)
        .collect();
    let mut lines = Lines { ends, before: 0 };
    for item in items {
        lines.visit(item);
    }
}

/// Parses a patch snippet as one node of the given category. Its blocks are not
/// settled yet, since that depends on where it goes.
pub fn parse_snippet(cat: Category, src: &str) -> R<Node> {
    parse_snippet_beside(cat, src, &Beside::default())
}

/// The same for a snippet that goes beside other declarations.
pub(crate) fn parse_snippet_beside(cat: Category, src: &str, beside: &Beside) -> R<Node> {
    let mut p = Parser::new(lex(src)?, 0);
    p.asks_for_kinds = crate::lexer::asks_for_kinds(src);
    p.beside = beside.clone();
    // What it means is known when it is in its place.
    p.keeps_stars = true;
    let mut node = match cat {
        Category::Item => p.item()?,
        Category::Param => p.commented(Parser::param)?,
        Category::Type => p.ty()?,
        Category::Effects => p.effects()?,
        Category::Block => p.block()?,
        Category::Stmt => p.stmt()?,
        Category::Expr => p.expr(0)?,
        Category::Arm => p.arm()?,
        Category::Variant => p.commented(Parser::variant)?,
        Category::FieldInit => p.field_init(None)?,
        Category::Pattern => p.pattern()?,
    };
    if *p.peek() != T::Eof {
        return p.err(
            "E0002",
            format!("unexpected {} after the snippet", p.peek().describe()),
        );
    }
    if !p.hoisted.is_empty() {
        let msg = "a patch adds one declaration at a time, none inside of another".to_string();
        return p.err("E0002", msg);
    }
    // Comments around something that has no line of its own go with its statement.
    let mut comments = mem::take(&mut p.loose);
    comments.extend(p.take_comments());
    if !comments.is_empty() {
        if !cat.has_comments() {
            return p.err(
                "E0004",
                "a comment stands above an item, a field, a variant, a statement or an arm; replace one of those to add it".to_string(),
            );
        }
        node.comments.extend(comments);
    }
    Ok(node)
}

struct Parser {
    toks: Vec<Token>,
    pos: usize,
    file: u32,
    last_end: u32,
    depth: u32,
    /// Reading what stands before the `{` of a statement, where `name {` does not
    /// start a struct literal.
    header: bool,
    /// A block of the current item ends in an expression without `;`.
    tails: bool,
    /// Comments inside of the current statement or item, where there is no place for
    /// them. They go above it.
    loose: Vec<String>,
    /// The next token is the number after a `-`.
    negated: bool,
    /// The type a `let` gives the variable whose value is being read.
    wanted: Option<Ty>,
    /// The type the function that is being read returns.
    returned: Option<Ty>,
    /// Where a value ends that is only looked at, as in `let b = s.as_bytes();`.
    lent_until: u32,
    /// Where the last chain ends that collect made a list of, without a call that says so.
    collected: u32,
    /// Where an `x.iter()` ends that is read as `x`.
    iter_until: u32,
    /// It is one, and no `x.into_iter()`.
    iter_lends: bool,
    /// The same for `x.iter().enumerate()`.
    counted_until: u32,
    /// Where `map.entry(key).or_default()` ends that stands for the place alone, `map[key]`.
    entry_until: u32,
    /// The type that was read last, and those of the variables and the fields so far, with the
    /// arrays in them, see `entries.rs`.
    written: Option<Ty>,
    types_written: Vec<(String, Ty)>,
    /// Whether there was a map with arrays as its values.
    has_kept_arrays: bool,
    /// The same without `x.into_iter()`, in a program in which it shows when a value goes away.
    seen_until: u32,
    /// Where the last statement with a `;` ended.
    ended_at: u32,
    /// What was made for the `let` that is read and has to stay as long as its variables: the
    /// statement that stands before it.
    made_before: Option<Node>,
    /// How many of those there were.
    kept: usize,
    /// Whether the variable of the `let` being read is taken apart by a pattern that need not
    /// fit, and the block behind its `else`.
    may_leave: bool,
    leaves: Option<Node>,
    /// The types with a function `drop`.
    ended: Vec<String>,
    /// Where the last `as_str()` that was left out ended.
    said_str: Option<usize>,
    /// Whether a lambda that is read here has to give an `option`.
    gives_to_option: bool,
    /// The function that is read now is called on such a one.
    starts_over: bool,
    /// Where a chain of calls ends that has an `iter()` in it, as only Rust has it.
    chain_until: u32,
    /// What the declarations of the file say.
    beside: Beside,
    /// Whether the file uses sockets, and the variables it makes with `BufReader::new`,
    /// see `sockets.rs`.
    sockets: bool,
    readers: HashSet<String>,
    /// The type an `impl` around the current function is for, with its type parameters. It
    /// is what `self` and `Self` stand for.
    of_type: Option<(Ty, Vec<Node>)>,
    /// What `type Name<T> = ..;` stands for: the names of its parameters and the type.
    aliases: HashMap<String, (Vec<String>, Ty)>,
    /// Those that have an array in them, with the lengths of these.
    aliased_arrays: HashMap<String, (Vec<String>, Ty)>,
    traits: HashMap<String, traits::Given>,
    /// What the types of the file have more than once: the type and the name.
    several: HashSet<(String, String)>,
    /// The types whose `clone` was written by hand.
    counted: Vec<String>,
    /// The names of all types of the file.
    own_types: Vec<String>,
    /// The file has such types, and calls macros.
    is_rust: bool,
    /// The types whose values can be compared by what they derive, each with the trait.
    derived: Vec<(String, String)>,
    /// The variables of the current function that stand for a text whose bytes they were made of,
    /// see `is_only_indexed`.
    seen_as_bytes: Vec<String>,
    /// The variables in scope that are references, and those that hide one.
    known: Vec<scopes::Known>,
    /// The parameters of the function whose head was read last that are `mut x: &T`.
    retargeted: Vec<targets::Own>,
    /// The functions of the file that return a `&mut`.
    lenders: Vec<String>,
    /// The functions that were read so far and take `&mut self`.
    changers: Vec<String>,
    /// The fields of the structs of the file.
    fields: HashMap<String, Vec<String>>,
    /// Variants that stand without the name of their enum, with their whole names.
    opened: HashMap<String, String>,
    /// Statements that belong behind the current one.
    after: Vec<Node>,
    /// Entries of maps that have to be there before the current statement, see `entries.rs`.
    before: Vec<Node>,
    /// The parts of parameters that are taken apart, and the names of those.
    apart: Vec<opened::Apart>,
    /// The function that is being read belongs to `Display`.
    shows: bool,
    /// The functions are those of an `impl Debug`.
    shows_debug: bool,
    /// They are those of an `impl LowerHex` or the like: what `fmt` is called here, and what
    /// `x.fmt(f)` is in there.
    shows_as: Option<(&'static str, &'static str)>,
    /// Declarations from inside of functions, and functions that a declaration stands for.
    hoisted: Vec<Node>,
    /// The type parameters of the function whose parameters are being read. There, `impl Shape`
    /// is one more.
    anonymous: Option<Vec<Node>>,
    /// The next type is declared with `#[derive(Default)]`.
    starts: bool,
    /// How many elements the arrays among its fields have, for an array of arrays the inner
    /// one first.
    lengths: Vec<(String, u32)>,
    /// The lengths of all arrays in the types read so far, since somebody asked last.
    arrays: Vec<u32>,
    /// How many lambdas there are around this point.
    lambdas: u32,
    /// The fields of structs that are arrays.
    array_fields: Vec<String>,
    /// What the type of the variable being read says about arrays.
    default_for: Option<habits::DefaultFor>,
    /// The variant with `#[default]` of the enum being read.
    first_variant: T,
    /// A `ref` was read in the pattern, so what it is for is lent, to be changed if there was
    /// a `mut` after one.
    lends: Option<bool>,
    /// How many of these there were so far.
    refs: usize,
    /// Where the last `iter()` ended.
    looked_until: u32,
    /// An arm of the current `match` gives a name without a `ref`, which can take something out
    /// of the value.
    takes: bool,
    /// The variables that give their values one by one, each with the token its function
    /// ends before.
    one_by_one: Vec<(String, usize)>,
    /// The functions of the file that do something that shows, see `late.rs`.
    acting: HashSet<String>,
    /// Those of them that were an iterator of Rust, which `{:?}` does not write as a list.
    handed_out: Vec<(String, usize)>,
    /// The bounds that were read last are those of an iterator.
    of_iterator: bool,
    /// The type parameters of the current function that are iterators.
    iterators: Vec<String>,
    /// The parameters that values are taken from, and whether they are handed over as lists.
    taken_from: Vec<(String, bool)>,
    /// The constants that are whole numbers, with their values.
    counts: Vec<(String, i128)>,
    /// The constants that have to do with the type parameters of their type, see
    /// `own_constants.rs`.
    with_types: HashSet<String>,
    /// What type parameters are if nothing is written, and the types that an `impl` gives to a
    /// trait, see `type_params.rs`.
    defaults: type_params::AllDefaults,
    /// The types that say so far what the sum or the product of several is.
    totals: Vec<String>,
    given: Vec<type_params::Given>,
    /// The traits that nothing but functions have, by name.
    by_functions: HashMap<String, type_params::OfFunctions>,
    /// The variables that are ranges whose ends the text says, each with the token its function
    /// ends before and how many numbers there are.
    far: Vec<(String, usize, i128)>,
    /// The variables that give their values one by one without a list of them.
    lazy: Vec<(String, usize)>,
    /// The functions of `impl From<A> for B` so far, by the names they got.
    conversions: HashMap<String, Node>,
    /// Those of them that only call another `from` of the type.
    handing: Vec<String>,
    /// The functions for operators so far, by their names, each with what stands on the right
    /// side.
    operands: HashMap<String, Vec<(Ty, Node)>>,
    /// Functions that were read already and that another `impl` has in full, see
    /// `by_argument.rs`.
    superseded: Vec<String>,
    /// Where chains of the function begin that an iterator was asked of, and whether that is what
    /// they still are: `.collect()` ends it.
    chains: Vec<(u32, bool)>,
    /// Whether the function that was declared last gives an iterator.
    gives_iterator: bool,
    /// What the file says about reading and writing by a trait.
    streams: streams::Streams,
    /// The arrays of the type that was read last whose length has a name.
    named_lengths: Vec<lengths::Length>,
    /// The type parameters of the function that are read now whose bound says what type they are.
    told_here: Vec<String>,
    /// The type parameters of a function that stand for what their values are turned into, as in
    /// `T: Into<i64>`.
    converted: Vec<String>,
    /// Something is read of which only its use says the type, so that it matters what is said.
    asks_for_kinds: bool,
    /// The functions of traits that gave a value as a `dyn Any`, see `any.rs`.
    gives_itself: Vec<String>,
    /// Whether the type that was read last has an array of a length that is not known here.
    has_unknown_length: bool,
    /// Whether the file says `TypeId`.
    asks_types: bool,
    /// The structs with such a field, by name.
    sized: HashMap<String, lengths::Sized>,
    /// The variables with such a length that the function begins with.
    asked: Vec<Node>,
    /// Which type parameters of the types of the file stand for a type that their bound says, as
    /// `F: Fn(i64) -> bool` does. They are no parameters here.
    told: HashMap<String, Vec<bool>>,
    /// What `impl Index` gives for the types that have one.
    elements: HashMap<String, Ty>,
    /// The variants of the enum being read, with the numbers that they are given.
    numbers: Vec<(String, Option<Node>)>,
    /// The next type is declared with `#[derive(PartialOrd)]`.
    ordered: bool,
    /// Whether a `*` is kept that can matter, see `handles.rs`.
    keeps_stars: bool,
    /// Whether the file has to do with entries of maps as values.
    has_entries: bool,
    /// The text asks how many owners a shared value has, so a copy that is made is said.
    counts_owners: bool,
    /// Whether there was such a star in the function being read.
    has_stars: bool,
    /// Functions of the library that a `use` lets stand by their last name.
    imported: Vec<&'static str>,
    /// Whether the file has to do with channels.
    has_channels: bool,
    /// The functions of an `impl Hash` are read, whose hasher is that of the library.
    in_hash: bool,
    /// The parameters of the current function that are a hasher, and those that are any kind of
    /// range.
    hashers: Vec<String>,
    any_ranges: Vec<String>,
    /// Those that have a `Clone`, in a file in which something leads to another value and is
    /// copied.
    cloned: Option<Vec<String>>,
    /// The fields and functions of such a file that are or give a `&`.
    lent_there: Vec<String>,
    /// The functions called `write_u8` and the like that something in the file is called with.
    written_parts: Vec<String>,
    /// The functions of the file that take an `impl RangeBounds`.
    bounded: Vec<String>,
    /// The file has something that changes although it is only lent.
    has_cells: bool,
    /// The arguments of `spawn` are read.
    for_thread: bool,
    /// The type of the ends of the channel that was read last: `channel::<i64>()`.
    ends: Option<Ty>,
    /// The names of the functions of the file: `std::cmp::max` is never one of them.
    functions: Vec<String>,
    /// The file is a module, or a part of one.
    in_module: bool,
}

impl Parser {
    fn new(toks: Vec<Token>, file: u32) -> Parser {
        Parser {
            beside: Beside::default(),
            sockets: false,
            readers: HashSet::new(),
            toks,
            pos: 0,
            file,
            last_end: 0,
            depth: 0,
            header: false,
            tails: false,
            loose: Vec::new(),
            negated: false,
            wanted: None,
            returned: None,
            lent_until: 0,
            collected: u32::MAX,
            iter_until: u32::MAX,
            iter_lends: false,
            counted_until: u32::MAX,
            entry_until: u32::MAX,
            written: None,
            types_written: Vec::new(),
            has_kept_arrays: false,
            seen_until: u32::MAX,
            ended_at: u32::MAX,
            made_before: None,
            kept: 0,
            may_leave: false,
            leaves: None,
            ended: Vec::new(),
            said_str: None,
            gives_to_option: false,
            starts_over: false,
            chain_until: u32::MAX,
            of_type: None,
            aliases: HashMap::new(),
            aliased_arrays: HashMap::new(),
            traits: HashMap::new(),
            several: HashSet::new(),
            counted: Vec::new(),
            own_types: Vec::new(),
            is_rust: false,
            derived: Vec::new(),
            seen_as_bytes: Vec::new(),
            known: Vec::new(),
            retargeted: Vec::new(),
            lenders: Vec::new(),
            changers: Vec::new(),
            fields: HashMap::new(),
            opened: HashMap::new(),
            apart: Vec::new(),
            after: Vec::new(),
            before: Vec::new(),
            shows: false,
            shows_debug: false,
            shows_as: None,
            hoisted: Vec::new(),
            anonymous: None,
            starts: false,
            lengths: Vec::new(),
            first_variant: T::Eof,
            arrays: Vec::new(),
            lambdas: 0,
            array_fields: Vec::new(),
            default_for: None,
            lends: None,
            refs: 0,
            looked_until: 0,
            takes: false,
            one_by_one: Vec::new(),
            acting: HashSet::new(),
            handed_out: Vec::new(),
            of_iterator: false,
            iterators: Vec::new(),
            taken_from: Vec::new(),
            counts: Vec::new(),
            with_types: HashSet::new(),
            defaults: HashMap::new(),
            totals: Vec::new(),
            by_functions: HashMap::new(),
            given: Vec::new(),
            far: Vec::new(),
            lazy: Vec::new(),
            conversions: HashMap::new(),
            handing: Vec::new(),
            operands: HashMap::new(),
            superseded: Vec::new(),
            chains: Vec::new(),
            gives_iterator: false,
            streams: streams::Streams::default(),
            named_lengths: Vec::new(),
            converted: Vec::new(),
            told_here: Vec::new(),
            asks_for_kinds: false,
            gives_itself: Vec::new(),
            asks_types: false,
            has_unknown_length: false,
            sized: HashMap::new(),
            asked: Vec::new(),
            told: HashMap::new(),
            elements: HashMap::new(),
            numbers: Vec::new(),
            ordered: false,
            keeps_stars: false,
            has_entries: false,
            counts_owners: false,
            has_stars: false,
            imported: Vec::new(),
            has_channels: false,
            in_hash: false,
            hashers: Vec::new(),
            any_ranges: Vec::new(),
            bounded: Vec::new(),
            cloned: None,
            lent_there: Vec::new(),
            written_parts: Vec::new(),
            has_cells: false,
            for_thread: false,
            ends: None,
            functions: Vec::new(),
            in_module: false,
        }
    }

    /// Goes on to the next token that starts an item at the start of a line.
    fn next_item(&mut self, src: &str) {
        let starts = |t: &Token| {
            let is_item = matches!(t.t, T::Fn | T::Struct | T::Enum | T::Const | T::Hash)
                || matches!(&t.t, T::Ident(w) if matches!(w.as_str(), "pub" | "impl" | "trait"));
            is_item && (t.start == 0 || src.as_bytes()[t.start as usize - 1] == b'\n')
        };
        let rest = &self.toks[self.pos + 1..];
        self.pos = match rest.iter().position(starts) {
            Some(i) => self.pos + 1 + i,
            None => self.toks.len() - 1,
        };
        *self = Parser {
            pos: self.pos,
            beside: mem::take(&mut self.beside),
            sockets: self.sockets,
            readers: mem::take(&mut self.readers),
            aliases: mem::take(&mut self.aliases),
            aliased_arrays: mem::take(&mut self.aliased_arrays),
            counts: mem::take(&mut self.counts),
            with_types: mem::take(&mut self.with_types),
            defaults: mem::take(&mut self.defaults),
            totals: mem::take(&mut self.totals),
            by_functions: mem::take(&mut self.by_functions),
            given: mem::take(&mut self.given),
            traits: mem::take(&mut self.traits),
            several: mem::take(&mut self.several),
            counted: mem::take(&mut self.counted),
            own_types: mem::take(&mut self.own_types),
            is_rust: self.is_rust,
            derived: mem::take(&mut self.derived),
            lenders: mem::take(&mut self.lenders),
            changers: mem::take(&mut self.changers),
            fields: mem::take(&mut self.fields),
            opened: mem::take(&mut self.opened),
            told: mem::take(&mut self.told),
            sized: mem::take(&mut self.sized),
            streams: mem::take(&mut self.streams),
            keeps_stars: self.keeps_stars,
            asks_for_kinds: self.asks_for_kinds,
            gives_itself: mem::take(&mut self.gives_itself),
            asks_types: self.asks_types,
            has_entries: self.has_entries,
            counts_owners: self.counts_owners,
            imported: mem::take(&mut self.imported),
            has_channels: self.has_channels,
            has_cells: self.has_cells,
            functions: mem::take(&mut self.functions),
            in_module: self.in_module,
            acting: mem::take(&mut self.acting),
            ..Parser::new(mem::take(&mut self.toks), self.file)
        };
    }

    fn too_deep<X>(&self) -> R<X> {
        self.err("E0006", format!("nesting or expression chain is too deep (limit {MAX_DEPTH} levels, {MAX_HEIGHT} nodes)"))
    }

    /// Runs `f` one nesting level deeper, refusing past `MAX_DEPTH`.
    fn nested<X>(&mut self, f: impl FnOnce(&mut Self) -> R<X>) -> R<X> {
        if self.depth >= MAX_DEPTH {
            return self.too_deep();
        }
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }

    fn peek(&self) -> &T {
        &self.toks[self.pos].t
    }

    fn peek2(&self) -> &T {
        self.toks
            .get(self.pos + 1)
            .map(|t| &t.t)
            .unwrap_or(&EOF_TOKEN)
    }

    fn cur(&self) -> &Token {
        &self.toks[self.pos]
    }

    fn span(&self, start: u32, end: u32) -> Span {
        Span {
            file: self.file,
            start,
            end,
        }
    }

    fn err<X>(&self, code: &'static str, msg: String) -> R<X> {
        let t = self.cur();
        Err(SyntaxError {
            code,
            msg,
            start: t.start,
            end: t.end,
        })
    }

    fn take_comments(&mut self) -> Vec<String> {
        let taken = mem::take(&mut self.toks[self.pos].comments);
        taken.into_iter().map(|c| c.text).collect()
    }

    /// The comments before the current token, with the empty lines after them.
    fn take_spaced_comments(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        for c in mem::take(&mut self.toks[self.pos].comments) {
            lines.push(c.text);
            if c.spaced {
                lines.push(EMPTY_LINE.to_string());
            }
        }
        lines
    }

    /// Reads something that has lines of its own, with the comments above it, those
    /// inside of it that belong to nothing smaller, and the one behind it.
    fn commented(&mut self, read: impl FnOnce(&mut Self) -> R<Node>) -> R<Node> {
        let above = self.take_comments();
        self.gather(above, read)
    }

    /// Like `commented`, with the comments `above` it already read.
    fn gather(&mut self, above: Vec<String>, read: impl FnOnce(&mut Self) -> R<Node>) -> R<Node> {
        let around = mem::take(&mut self.loose);
        let node = read(self)?;
        let inside = mem::replace(&mut self.loose, around);
        let mut comments = above;
        comments.extend(inside);
        comments.extend(self.take_trailing());
        Ok(node.with_comments(comments))
    }

    /// The comments on the rest of the line that ends here.
    fn take_trailing(&mut self) -> Vec<String> {
        let comments: &mut Vec<Comment> = &mut self.toks[self.pos].comments;
        let count = comments.iter().take_while(|c| c.trails).count();
        comments.drain(..count).map(|c| c.text).collect()
    }

    /// Consumes the current token. Comments still attached to it have no place of their
    /// own and go to the statement or the item around it.
    fn bump(&mut self) -> R<(T, u32, u32)> {
        let comments = self.take_comments();
        self.loose.extend(comments);
        let tok = &mut self.toks[self.pos];
        let (s, e) = (tok.start, tok.end);
        if tok.t == T::Eof {
            return Ok((T::Eof, s, e));
        }
        // What some of them leave behind says how the value after them is used.
        let left = match tok.t {
            T::Amp => T::Amp,
            T::Mut => T::Mut,
            T::LParen => T::LParen,
            T::Assign => T::Assign,
            T::Match => T::Match,
            T::In => T::In,
            _ => T::Eof,
        };
        let t = mem::replace(&mut tok.t, left);
        self.pos += 1;
        self.last_end = e;
        Ok((t, s, e))
    }

    fn expect(&mut self, want: T) -> R<(u32, u32)> {
        if *self.peek() == want {
            let (_, s, e) = self.bump()?;
            Ok((s, e))
        } else {
            let found = self.peek().describe();
            if let Some(hint) = self.slip() {
                return self.err("E0002", format!("found {found}; {hint}"));
            }
            let msg = format!("expected {}, found {found}", want.describe());
            // What is missing is missing here, not where the next line starts.
            if want == T::Semi {
                let end = self.last_end;
                return Err(SyntaxError {
                    code: "E0002",
                    msg,
                    start: end.saturating_sub(1),
                    end,
                });
            }
            self.err("E0002", msg)
        }
    }

    /// What to say when the current token is how other languages write something here.
    pub(super) fn slip(&self) -> Option<&'static str> {
        Some(match (self.peek(), self.peek2()) {
            (T::Ident(w), _) => match w.as_str() {
                "and" => "`a and b` is `a && b`",
                "or" => "`a or b` is `a || b`",
                "not" => "`not a` is `!a`",
                "elif" | "elsif" | "elseif" => "write `else if`",
                "where" => "there are no bounds: every type can be compared, ordered, cloned, hashed and printed",
                "then" | "do" => "what belongs together stands between `{` and `}`",
                _ => return None,
            },
            (T::Colon, T::Assign) => "a variable is declared with `let x = value;`",
            (T::Colon, _) => "a block has no `:` before it, it stands between `{` and `}`",
            _ => return None,
        })
    }

    /// Consumes the current token if it is `t`.
    fn eat(&mut self, t: &T) -> R<bool> {
        if self.peek() != t {
            return Ok(false);
        }
        self.bump()?;
        Ok(true)
    }

    fn is_word(&self, word: &str) -> bool {
        matches!(self.peek(), T::Ident(w) if w == word)
    }

    /// Runs `f` with `header` set, or cleared inside brackets.
    fn in_header<X>(&mut self, header: bool, f: impl FnOnce(&mut Self) -> R<X>) -> R<X> {
        let before = mem::replace(&mut self.header, header);
        let r = f(self);
        self.header = before;
        r
    }

    /// Items separated by commas up to `close`, which is consumed too; returns
    /// where it ends.
    fn list(&mut self, close: &T, mut item: impl FnMut(&mut Self) -> R<()>) -> R<u32> {
        while self.peek() != close {
            item(self)?;
            if !self.eat(&T::Comma)? {
                break;
            }
        }
        Ok(self.expect(close.clone())?.1)
    }

    /// A plain name: no field path (`p.x`) and no `::` allowed.
    fn ident(&mut self, what: &str) -> R<(String, u32, u32)> {
        let (name, s, e) = self.path(what)?;
        if RESERVED.contains(&name.as_str()) {
            return Err(SyntaxError {
                code: "E0009",
                msg: format!(
                    "`{name}` is a word of the language, or may become one, and cannot be {what}"
                ),
                start: s,
                end: e,
            });
        }
        if name.contains(['.', ':']) {
            let why = if name.contains('.') {
                "is a field path"
            } else {
                "has several parts"
            };
            return Err(SyntaxError {
                code: "E0009",
                msg: format!("{what} is a single word; `{name}` {why}"),
                start: s,
                end: e,
            });
        }
        Ok((name, s, e))
    }

    /// A name that may be a field path such as `p.a.x`.
    fn path(&mut self, what: &str) -> R<(String, u32, u32)> {
        if !matches!(self.peek(), T::Ident(_)) {
            return self.err(
                "E0002",
                format!("expected {what}, found {}", self.peek().describe()),
            );
        }
        match self.bump()? {
            (T::Ident(n), s, e) => Ok((n, s, e)),
            _ => self.err("E0002", format!("expected {what}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// So it can be left out there, where it would be done for every function that is read.
    #[test]
    fn what_reads_a_text_as_rust_changes_nothing_in_the_library() {
        for os in [crate::link::Os::Windows, crate::link::Os::Linux] {
            let library = crate::prelude::project(os).expect("the library parses");
            for file in &library.files {
                let mut errors = Vec::new();
                let before = lex_all(&file.text, &mut errors);
                let mut after = before.clone();
                errors.extend(read_as_rust(&mut after, "", &Arc::default(), false).1);
                assert!(errors.is_empty(), "{errors:?}");
                assert_eq!(before.len(), after.len());
                for (a, b) in before.iter().zip(&after) {
                    assert_eq!((&a.t, a.start, a.end), (&b.t, b.start, b.end));
                    assert_eq!(a.comments, b.comments);
                }
            }
        }
    }
}
