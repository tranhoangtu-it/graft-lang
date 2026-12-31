//! Lowers the checked tree to words (`ir.rs`), one function at a time.
//!
//! `layout.rs` says which words a value is made of. A variable is kept in one local
//! per word, so that the code generator can give each a register; an array is a
//! block of the frame, and so is what is mostly used through its address. A
//! function that returns more than one word takes the address to store them at as
//! an extra last argument.
//!
//! Evaluation order is the order of the source, and an assignment evaluates its
//! value before its target. A value is a list of expressions that are still to be
//! evaluated; whatever has to run before them is a statement. Whenever statements
//! follow, the pending expressions they could affect are worked out first
//! (`values.rs`).
//!
//! What owns something on the heap is freed when its variable goes out of scope,
//! unless it was moved away (`flow.rs`).
//!
//! Runs after the checker, so the tree is known to be well typed, every expression
//! carries its type and every name what it refers to.

mod backwards;
mod calls;
mod control;
mod doors;
mod ends;
mod exprs;
mod flow;
mod glue;
mod handles;
mod hashing;
mod json;
mod lambdas;
mod lazy;
mod lines;
mod list_patterns;
mod matches;
mod names;
mod nested;
mod numeric;
mod objects;
mod once;
mod put_in;
mod show;
mod stmts;
mod types;
mod values;
mod wide;

use std::collections::HashSet;

use crate::ast::{Kind, Node};
use crate::check;
use crate::codegen::{self, FnCode};
use crate::defs::{self, Signatures, PLACE_PARAMS};
use crate::instance::{Glue, Instance};
use crate::ir::{Bin, Door, Expr, Func, Local, Stmt};
use crate::layout::Layouts;
use crate::link::Os;
use crate::par::par_map;
use crate::prelude;
use crate::types::Ty;

pub(crate) use exprs::is_place;
use flow::{Flow, Loop, Var};
use lambdas::{Around, Body};
pub(crate) use objects::Word;
use values::Place;

type R<X> = Result<X, String>;

/// Whether an item has code by itself. One with type parameters has some for the types it is
/// used with, and one whose values come one by one is put in where it is called.
pub(crate) fn has_code(item: &Node) -> bool {
    item.kind == Kind::Fn && !defs::is_generic(item) && !defs::is_generator(item)
}

/// Machine code for one item: `None` for items that produce none by themselves.
pub fn compile_item(item: &Node, sigs: &Signatures) -> R<Option<FnCode>> {
    if !has_code(item) {
        return Ok(None);
    }
    compile_function(item, &item.val, &[], sigs, sigs, None, false).map(Some)
}

/// The same for a program that gets other code while it runs.
fn compile_hot_item(item: &Node, sigs: &Signatures) -> R<Option<FnCode>> {
    if !has_code(item) {
        return Ok(None);
    }
    compile_function(item, &item.val, &[], sigs, sigs, None, true).map(Some)
}

/// Functions per parallel work item.
const CHUNK: usize = 128;

/// Machine code for every function among `items`, in order.
pub fn compile_items(items: &[Node], sigs: &Signatures, is_hot: bool) -> R<Vec<FnCode>> {
    let compile = if is_hot {
        compile_hot_item
    } else {
        compile_item
    };
    let chunks: Vec<&[Node]> = items.chunks(CHUNK).collect();
    let compiled = par_map(&chunks, |part| {
        part.iter()
            .filter_map(|item| compile(item, sigs).transpose())
            .collect::<R<Vec<FnCode>>>()
    });
    let mut codes = Vec::with_capacity(items.len());
    for part in compiled {
        codes.extend(part?);
    }
    Ok(codes)
}

/// Finds a function of the program by its full name.
pub(crate) type FindItem<'a> = &'a (dyn Fn(&str) -> Option<&'a Node> + Sync);

/// A function in words, with the place it was written.
pub(crate) struct Lowered {
    pub(crate) func: Func,
    pub(crate) file: u32,
    pub(crate) line: u32,
}

/// Something that exists because it is used: a function, or the data of a table.
pub(crate) enum Made {
    Function(Lowered),
    Table(FnCode),
}

/// What the code of a function depends on besides the function.
#[derive(Clone, Copy)]
pub(crate) struct Mode {
    /// The program has threads.
    pub(crate) threads: bool,
    /// It can get other code while it runs.
    pub(crate) is_hot: bool,
}

/// Machine code for something that exists because it is used.
pub(crate) fn compile_instance(
    what: Instance,
    os: Os,
    mode: Mode,
    sigs: &Signatures,
    find: FindItem<'_>,
) -> R<FnCode> {
    match lower_instance(what, os, mode, sigs, find)? {
        Made::Function(lowered) => compile_lowered(&lowered),
        Made::Table(code) => Ok(code),
    }
}

/// The same before it is machine code.
pub(crate) fn lower_instance(
    what: Instance,
    os: Os,
    mode: Mode,
    sigs: &Signatures,
    find: FindItem<'_>,
) -> R<Made> {
    let symbol = what.symbol();
    let in_no_file = |func| {
        Made::Function(Lowered {
            func,
            file: u32::MAX,
            line: 0,
        })
    };
    match what {
        Instance::Fn(name, args) => {
            let is_object = matches!(args.first(), Some(Ty::Dyn(..)));
            if is_object && sigs.trait_function(name).is_some() {
                let func = Lowerer::new(sigs, sigs, Ty::Unit).dispatch(name, args, symbol)?;
                return Ok(in_no_file(func));
            }
            if let Some(item) = find(name) {
                return lower_function(item, &symbol, args, sigs, sigs, None, mode.is_hot)
                    .map(Made::Function);
            }
            let library = prelude::library(os)?;
            match library.function(name)? {
                Some(item) => {
                    let threads = mode.threads.then_some(os);
                    let sigs_there = &library.sigs;
                    let made =
                        lower_function(item, &symbol, args, sigs_there, sigs, threads, false)?;
                    Ok(Made::Function(Lowered {
                        file: u32::MAX,
                        ..made
                    }))
                }
                None => Err(format!("internal error: no function `{name}`")),
            }
        }
        Instance::Glue(glue, ty) => {
            let mut lowerer = Lowerer::new(sigs, sigs, Ty::Unit);
            Ok(in_no_file(match glue {
                Glue::Taken(name) => lowerer.taken(name, ty, symbol)?,
                _ => lowerer.glue(glue, ty, symbol)?,
            }))
        }
        Instance::Object(ty, of) => {
            let mut lowerer = Lowerer::new(sigs, sigs, Ty::Unit);
            let words = lowerer.object_words(ty, of)?;
            let table = codegen::gen_object(symbol, &words, lowerer.needs);
            Ok(Made::Table(table))
        }
        Instance::Table(name, word) => {
            let own = sigs.constant(name).is_some();
            let sigs = if own {
                sigs
            } else {
                &prelude::library(os)?.sigs
            };
            let cells = Lowerer::new(sigs, sigs, Ty::Unit).constant_cells(name)?;
            Ok(Made::Table(codegen::gen_table(symbol, &cells[word])))
        }
    }
}

fn compile_lowered(lowered: &Lowered) -> R<FnCode> {
    let mut code = codegen::gen_fn(&lowered.func)?;
    code.file = lowered.file;
    code.line = lowered.line;
    Ok(code)
}

fn compile_function(
    item: &Node,
    symbol: &str,
    args: &'static [Ty],
    sigs: &Signatures,
    types: &Signatures,
    threads: Option<Os>,
    is_hot: bool,
) -> R<FnCode> {
    compile_lowered(&lower_function(
        item, symbol, args, sigs, types, threads, is_hot,
    )?)
}

/// A function of the program without type parameters. None for other items.
pub(crate) fn lower_item(item: &Node, sigs: &Signatures) -> R<Option<Lowered>> {
    if !has_code(item) {
        return Ok(None);
    }
    lower_function(item, &item.val, &[], sigs, sigs, None, false).map(Some)
}

/// `sigs` holds the functions the item can call, `types` the types of the program,
/// which can be type arguments of a function of the library.
fn lower_function(
    item: &Node,
    symbol: &str,
    args: &'static [Ty],
    sigs: &Signatures,
    types: &Signatures,
    threads: Option<Os>,
    is_hot: bool,
) -> R<Lowered> {
    check::ensure_typed(item, sigs)?;
    Ok(Lowered {
        func: function(item, symbol, args, sigs, types, threads, is_hot)?,
        file: item.span.file,
        line: item.line.get(),
    })
}

/// The words of one function, with `args` for its type parameters.
pub(crate) fn function(
    f: &Node,
    symbol: &str,
    args: &'static [Ty],
    sigs: &Signatures,
    types: &Signatures,
    threads: Option<Os>,
    is_hot: bool,
) -> R<Func> {
    let Some(sig) = sigs.function(&f.val) else {
        return internal(format!("no signature of `{}`", f.val));
    };
    let mut lowerer = Lowerer::new(sigs, types, types.filled(sig.ret, &sig.generics, args));
    lowerer.symbol = symbol.to_string();
    lowerer.generics.clone_from(&sig.generics);
    lowerer.args = args;
    lowerer.is_hot = is_hot;
    lowerer.first_line = f.line.get();
    lowerer.threads = threads;
    lowerer.function(f, &sig.params, sig.wants_place)
}

struct Lowerer<'a> {
    /// The functions and constants the code can name.
    sigs: &'a Signatures,
    /// The types there are.
    types: &'a Signatures,
    layouts: Layouts<'a>,
    symbol: String,
    /// The name a runtime error gives the function and its lambdas.
    title: String,
    generics: Vec<&'static str>,
    args: &'static [Ty],
    /// Line of the `fn` keyword; the lines handed on count from it.
    first_line: u32,
    /// The variables in scope, innermost last, and the values without a name that
    /// have to be freed.
    vars: Vec<Var<'a>>,
    flow: Flow,
    loops: Vec<Loop<'a>>,
    /// The name of the loop that comes next.
    label: &'a str,
    /// Names of variables a `match` changes in place, which need an address.
    in_memory: HashSet<&'a str>,
    locals: Vec<usize>,
    /// Blocks that are written once, by the statements that make them.
    frozen: Vec<bool>,
    /// Word locals that hold an address in this function's frame.
    framed: HashSet<Local>,
    /// The statements of the block being lowered.
    out: Vec<Stmt>,
    ret: Ty,
    /// Holds the address a result of several words is stored at.
    ret_at: Option<Local>,
    /// The line and the record to blame, when the caller handed them on.
    place: Option<(Local, Local)>,
    needs: Vec<Instance>,
    /// The program says at this point that a copy is made.
    is_told: bool,
    /// The lambdas of the function.
    inner: Vec<Func>,
    /// The functions around the lambda that is being lowered, the innermost last.
    outer: Vec<Body<'a>>,
    around: Option<Around<'a>>,
    /// The line of the last list whose elements got names.
    names_line: u32,
    /// The first variable of the function whose code is being put in here.
    base: usize,
    /// The line to blame for all of that.
    at_line: Option<u32>,
    /// The system, for a function of the library in a program with threads.
    threads: Option<Os>,
    /// Whether the function asks for that.
    knows_threads: bool,
    /// Whether the program can get other code while it runs, see `doors.rs`.
    is_hot: bool,
    doors: Vec<Door>,
    /// The statements that give back the value the body of the function ends in.
    lasts: Vec<&'a Node>,
    /// Where the variables start of the statements and the blocks that are being worked out,
    /// from the outermost on, see `in_order_of_ends`.
    frames: Vec<usize>,
    /// The next `match` is what a block ends in.
    ends_block: bool,
    /// The calls of `zip`, by their addresses, that look how long their sides are.
    counting: Vec<usize>,
    /// The text that is handed on to a function which writes it.
    handed_on: Option<&'a Node>,
    /// What is taken out of a place is a copy, see `numeric.rs`.
    copies: bool,
}

fn internal<X>(what: impl std::fmt::Display) -> R<X> {
    Err(format!("internal error: {what}"))
}

impl<'a> Lowerer<'a> {
    fn new(sigs: &'a Signatures, types: &'a Signatures, ret: Ty) -> Lowerer<'a> {
        Lowerer {
            sigs,
            types,
            layouts: Layouts::new(types),
            symbol: String::new(),
            title: String::new(),
            generics: Vec::new(),
            args: &[],
            first_line: 0,
            vars: Vec::new(),
            flow: Flow::default(),
            loops: Vec::new(),
            label: "",
            in_memory: HashSet::new(),
            locals: Vec::new(),
            frozen: Vec::new(),
            framed: HashSet::new(),
            out: Vec::new(),
            ret,
            ret_at: None,
            place: None,
            needs: Vec::new(),
            // What the library copies was looked at where it is called.
            is_told: sigs.runtime,
            inner: Vec::new(),
            outer: Vec::new(),
            around: None,
            names_line: 0,
            base: 0,
            at_line: None,
            threads: None,
            knows_threads: false,
            is_hot: false,
            doors: Vec::new(),
            lasts: Vec::new(),
            frames: Vec::new(),
            ends_block: false,
            counting: Vec::new(),
            handed_on: None,
            copies: false,
        }
    }

    fn function(&mut self, f: &'a Node, types: &[Ty], wants_place: bool) -> R<Func> {
        let body = &f.kids[3];
        self.title.clone_from(&f.val);
        flow::changed_in_place(body, &mut self.in_memory);
        flow::looked_into(body, &mut self.in_memory);
        let mut params = Vec::new();
        for (p, ty) in f.kids[0].kids.iter().zip(types) {
            let ty = self.concrete(*ty);
            self.parameter(&p.val, ty, &mut params)?;
        }
        if wants_place {
            let [line, site] = [self.word_local(), self.word_local()];
            params.extend([line, site]);
            self.place = Some((line, site));
            for (name, local) in PLACE_PARAMS.into_iter().zip([line, site]) {
                let words = Place::Words(vec![Expr::Get(local)]);
                self.vars.push(Var::plain(name, Ty::I64, words));
            }
        }
        if self.layouts.width(self.ret)? > 1 {
            let at = self.word_local();
            params.push(at);
            self.ret_at = Some(at);
        }
        let mut first = 0;
        if self.types.has_destructors() {
            self.find_lasts(body);
            first = self.take_parameters_apart(body)?;
        }
        self.block_from(body, first)?;
        self.leave(0)?;
        let symbol = std::mem::take(&mut self.symbol);
        let mut func = self.finish(symbol, f.val.clone(), params);
        for door in 0..func.doors.len() {
            if !doors::is_complete(&func, door) {
                func.doors[door].key.clear();
            }
        }
        Ok(func)
    }

    fn finish(&mut self, symbol: String, title: String, params: Vec<Local>) -> Func {
        Func {
            symbol,
            title,
            params,
            locals: std::mem::take(&mut self.locals),
            body: std::mem::take(&mut self.out),
            place: self.place,
            needs: std::mem::take(&mut self.needs),
            inner: std::mem::take(&mut self.inner),
            env: None,
            knows_threads: self.knows_threads,
            doors: std::mem::take(&mut self.doors),
            key: String::new(),
        }
    }

    /// Declares a parameter of type `ty` and adds the words it comes in.
    fn parameter(&mut self, name: &'a str, ty: Ty, params: &mut Vec<Local>) -> R<()> {
        if let Ty::Ref(inner, mutable) = ty {
            let l = self.word_local();
            params.push(l);
            let place = if mutable || self.layouts.width(*inner)? != 1 {
                Place::at(Expr::Get(l))
            } else {
                Place::Words(vec![Expr::Get(l)])
            };
            self.vars.push(Var {
                is_lent: true,
                ..Var::plain(name, *inner, place)
            });
            return Ok(());
        }
        let words = self.word_locals(self.layouts.width(ty)?);
        params.extend_from_slice(&words);
        let values = words.into_iter().map(Expr::Get).collect();
        if self.wants_memory(name, ty) {
            return self.declare(name, ty, values);
        }
        let owners = self.layouts.owners(ty)?;
        self.vars.push(Var {
            owners,
            is_lent: matches!(ty, Ty::Slice(..)),
            ..Var::plain(name, ty, Place::Words(values))
        });
        Ok(())
    }

    // ---- locals and types -------------------------------------------------

    fn local(&mut self, block_words: usize, frozen: bool) -> Local {
        self.locals.push(block_words);
        self.frozen.push(frozen);
        self.locals.len() - 1
    }

    fn word_local(&mut self) -> Local {
        self.local(0, false)
    }

    fn word_locals(&mut self, count: usize) -> Vec<Local> {
        (0..count).map(|_| self.word_local()).collect()
    }

    /// A type with the type arguments of this instance filled in.
    fn concrete(&self, ty: Ty) -> Ty {
        if self.generics.is_empty() {
            return ty;
        }
        self.types.filled(ty, &self.generics, self.args)
    }

    /// The type the checker found for an expression or a declaration.
    fn ty(&self, n: &Node) -> R<Ty> {
        match n.ty.get() {
            Some(t) => Ok(self.concrete(t)),
            None => internal(format!("no type for `{}` ({})", n.val, n.kind.name())),
        }
    }

    /// The type of an operand: that of the value where a function gives the place of one.
    fn seen(&self, n: &Node) -> R<Ty> {
        Ok(self.ty(n)?.target())
    }

    /// What the checker found a name to refer to: the full name and type arguments.
    fn target(&self, n: &Node) -> Option<(&'static str, &'static [Ty])> {
        match self.concrete(n.target.get()?) {
            Ty::Named(name, args) => Some((name, args)),
            _ => None,
        }
    }

    fn line(&self, n: &Node) -> u32 {
        self.at_line
            .unwrap_or_else(|| n.line.get().saturating_sub(self.first_line))
    }

    /// The two words that say which place of the program to blame: this one, or
    /// the one this function was called from.
    fn blame(&self, n: &Node) -> [Expr; 2] {
        self.blame_line(self.line(n))
    }

    fn blame_line(&self, line: u32) -> [Expr; 2] {
        match self.place {
            Some((line, site)) => [Expr::Get(line), Expr::Get(site)],
            None => [Expr::Const(i64::from(line)), Expr::Site],
        }
    }

    // ---- calls of the runtime ---------------------------------------------

    fn need(&mut self, what: Instance) -> String {
        let what = match what {
            Instance::Fn(name, types @ [of]) if of.is_known_by_trait() => {
                Instance::Fn(objects::of_views(name).unwrap_or(name), types)
            }
            what => what,
        };
        if !self.needs.contains(&what) {
            self.needs.push(what);
        }
        what.symbol()
    }

    /// A call of a function of the library that has no type parameters.
    fn runtime(&mut self, name: &'static str, args: Vec<Expr>) -> Expr {
        self.library(name, &[], args)
    }

    fn library(&mut self, name: &'static str, types: &'static [Ty], args: Vec<Expr>) -> Expr {
        let symbol = self.need(Instance::Fn(name, types));
        Expr::call(&symbol, args)
    }

    /// Runs `lower` with an empty list of statements and returns what it added.
    fn aside(&mut self, lower: impl FnOnce(&mut Self) -> R<()>) -> R<Vec<Stmt>> {
        let outer = std::mem::take(&mut self.out);
        let result = lower(self);
        let inner = std::mem::replace(&mut self.out, outer);
        result.map(|()| inner)
    }
}

fn add(e: Expr, by: i64) -> Expr {
    Expr::bin(Bin::Add, e, Expr::Const(by))
}
