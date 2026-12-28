//! Lowers the checked tree to words (`ir.rs`), one function at a time.
//!
//! A value is one or more 64-bit words: a number, a bool, a text, a vec or a
//! string is one, a struct is the words of its fields in declaration order. A
//! variable is kept in one local per word, so the code generator can give each a
//! register; an array is a block of the frame. A function that returns more than
//! one word takes the address to store them at as an extra last argument.
//!
//! Evaluation order is the order of the source, and an assignment evaluates its
//! value before its target. A value of several words is a list of expressions
//! that are still to be evaluated; whatever has to run before them is pushed to a
//! statement list first. Whenever more statements follow, the pending expressions
//! that those statements could affect are moved into temporaries (`settle`).
//!
//! Runs after the checker, so the tree is known to be well typed and every
//! expression carries its type.

use crate::asm::Rt;
use crate::ast::{Kind, Node};
use crate::builtins::prelude_name;
use crate::check::{self, Signatures};
use crate::codegen::{self, FnCode};
use crate::ir::{Bin, Callee, Expr, Func, Local, Stmt, Un};
use crate::par::par_map;
use crate::types::Ty;

/// The prelude function that frees a vec or a string.
const FREE: &str = "__drop";
/// Deepest struct nesting the lowering follows; the checker rejects cycles.
const MAX_NESTING: usize = 64;

type R<X> = Result<X, String>;

/// Machine code for one item: `None` for items that produce none (structs).
pub fn compile_item(item: &Node, sigs: &Signatures) -> R<Option<FnCode>> {
    if item.kind != Kind::Fn {
        return Ok(None);
    }
    check::ensure_typed(item, sigs)?;
    let owned = crate::ownership::elaborate(item, sigs);
    let mut code = codegen::gen_fn(&function(&owned, sigs)?)?;
    code.file = item.span.file;
    code.line = item.line.get();
    Ok(Some(code))
}

/// Functions per parallel work item.
const CHUNK: usize = 128;

/// Machine code for every function among `items`, in order.
pub fn compile_items(items: &[Node], sigs: &Signatures) -> R<Vec<FnCode>> {
    let chunks: Vec<&[Node]> = items.chunks(CHUNK).collect();
    let compiled = par_map(&chunks, |part| {
        part.iter()
            .filter_map(|item| compile_item(item, sigs).transpose())
            .collect::<R<Vec<FnCode>>>()
    });
    let mut codes = Vec::with_capacity(items.len());
    for part in compiled {
        codes.extend(part?);
    }
    Ok(codes)
}

/// The words of one function.
pub fn function(f: &Node, sigs: &Signatures) -> R<Func> {
    let mut lowerer = Lowerer {
        sigs,
        first_line: f.line.get(),
        scopes: Vec::new(),
        locals: Vec::new(),
        frozen: Vec::new(),
        ret: None,
    };
    lowerer.function(f)
}

/// Where a variable is kept.
#[derive(Clone)]
enum Home {
    /// One local per word.
    Words(Vec<Local>),
    /// A block of the frame.
    Block(Local),
}

struct Var {
    ty: Ty,
    home: Home,
}

/// Something that can be read and assigned.
enum Place {
    Words(Vec<Local>),
    /// Consecutive words starting `offset` bytes after the address `base`.
    Memory {
        base: Expr,
        offset: i32,
    },
}

struct Lowerer<'a> {
    sigs: &'a Signatures,
    /// Line of the `fn` keyword; the lines handed on count from it.
    first_line: u32,
    /// Variables in scope, innermost block last.
    scopes: Vec<Vec<(&'a str, Var)>>,
    locals: Vec<usize>,
    /// Blocks that are written once, by the statement that makes them.
    frozen: Vec<bool>,
    /// Holds the address a result of several words is stored at.
    ret: Option<Local>,
}

fn internal<X>(what: impl std::fmt::Display) -> R<X> {
    Err(format!("internal error: {what}"))
}

/// The type the checker found for an expression or a `let`.
fn type_of(n: &Node) -> R<Ty> {
    match n.ty.get() {
        Some(t) => Ok(t),
        None => internal(format!("no type for `{}` ({})", n.val, n.kind.name())),
    }
}

/// The words a type takes as a value.
fn width_in(sigs: &Signatures, ty: Ty, depth: usize) -> R<usize> {
    match ty {
        Ty::Unit => Ok(0),
        Ty::Named(name, _) => {
            if depth > MAX_NESTING {
                return internal(format!("struct `{name}` nests too deeply"));
            }
            match sigs.struct_fields(name) {
                Some(fields) => fields
                    .iter()
                    .map(|(_, t)| width_in(sigs, *t, depth + 1))
                    .sum(),
                None => internal(format!("unknown struct `{name}`")),
            }
        }
        _ => Ok(1),
    }
}

/// The value of an integer literal; the magnitude of `i64::MIN` wraps to it.
fn int_literal(text: &str) -> R<i64> {
    match text.parse::<u64>() {
        Ok(v) => Ok(v as i64),
        Err(_) => internal(format!("bad literal `{text}`")),
    }
}

fn binary_op(op: &str) -> R<Bin> {
    Ok(match op {
        "+" => Bin::Add,
        "-" => Bin::Sub,
        "*" => Bin::Mul,
        "==" => Bin::Eq,
        "!=" => Bin::Ne,
        "<" => Bin::Lt,
        "<=" => Bin::Le,
        ">" => Bin::Gt,
        ">=" => Bin::Ge,
        other => return internal(format!("unknown operator `{other}`")),
    })
}

impl<'a> Lowerer<'a> {
    fn function(&mut self, f: &'a Node) -> R<Func> {
        let mut params = Vec::new();
        let mut scope = Vec::new();
        for p in &f.kids[0].kids {
            let Some(ty) = Ty::parse(&p.kids[0].val) else {
                return internal(format!("bad type `{}`", p.kids[0].val));
            };
            let words = self.words(ty)?;
            params.extend_from_slice(&words);
            let home = Home::Words(words);
            scope.push((p.val.as_str(), Var { ty, home }));
        }
        let ret = Ty::parse(&f.kids[1].val).unwrap_or(Ty::Unit);
        if self.width(ret)? > 1 {
            let at = self.word_local();
            params.push(at);
            self.ret = Some(at);
        }
        self.scopes.push(scope);
        let mut body = Vec::new();
        self.block(&f.kids[3], &mut body)?;
        Ok(Func {
            symbol: f.val.clone(),
            title: f.val.clone(),
            params,
            locals: std::mem::take(&mut self.locals),
            body,
        })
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

    /// Fresh locals for a value of type `ty`.
    fn words(&mut self, ty: Ty) -> R<Vec<Local>> {
        let width = self.width(ty)?;
        Ok((0..width).map(|_| self.word_local()).collect())
    }

    fn width(&self, ty: Ty) -> R<usize> {
        match ty {
            Ty::Named(..) => width_in(self.sigs, ty, 0),
            Ty::Unit => Ok(0),
            _ => Ok(1),
        }
    }

    /// Where the field `name` starts inside a value of type `ty`, in words, and
    /// its type.
    fn field(&self, ty: Ty, name: &str) -> R<(usize, Ty)> {
        let Ty::Named(strukt, _) = ty else {
            return internal(format!("`{}` has no fields", ty.name()));
        };
        let mut at = 0;
        for (field, t) in self.sigs.struct_fields(strukt).unwrap_or(&[]) {
            if field == name {
                return Ok((at, *t));
            }
            at += self.width(*t)?;
        }
        internal(format!("struct `{strukt}` has no field `{name}`"))
    }

    fn line(&self, n: &Node) -> u32 {
        n.line.get().saturating_sub(self.first_line)
    }

    // ---- places -----------------------------------------------------------

    fn find(&self, name: &str) -> R<&Var> {
        let found = self
            .scopes
            .iter()
            .rev()
            .find_map(|s| s.iter().rev().find(|(n, _)| *n == name).map(|(_, v)| v));
        match found {
            Some(v) => Ok(v),
            None => internal(format!("unresolved variable `{name}`")),
        }
    }

    /// What a name, possibly followed by fields (`p.a.x`), stands for.
    fn named_place(&self, path: &str) -> R<(Place, Ty)> {
        let mut segments = path.split('.');
        let var = self.find(segments.next().unwrap_or(path))?;
        let (mut at, mut ty) = (0, var.ty);
        for name in segments {
            let (skip, t) = self.field(ty, name)?;
            at += skip;
            ty = t;
        }
        let place = match &var.home {
            Home::Words(words) => {
                let width = self.width(ty)?;
                Place::Words(words[at..at + width].to_vec())
            }
            Home::Block(l) => Place::Memory {
                base: Expr::Addr(*l, 0),
                offset: 8 * at as i32,
            },
        };
        Ok((place, ty))
    }

    /// The address of the object `{len, elements}` a variable is or points to.
    fn object(&self, name: &str) -> R<(Expr, Ty)> {
        let (place, ty) = self.named_place(name)?;
        let address = match (ty, place) {
            (Ty::Arr(..), Place::Memory { base, .. }) => base,
            (_, Place::Words(words)) if words.len() == 1 => Expr::Get(words[0]),
            (_, Place::Memory { base, offset }) => base.load(offset),
            _ => return internal(format!("`{name}` is not an object")),
        };
        Ok((address, ty))
    }

    /// The value of a variable of one word; an array stands for its address.
    fn variable_word(&self, path: &str) -> R<Expr> {
        match self.named_place(path)? {
            (_, Ty::Arr(..)) => Ok(self.object(path)?.0),
            (place, _) => Self::read_word(place),
        }
    }

    /// `name[index]`, checked against the length when the place is used.
    fn element(&mut self, name: &str, index: &'a Node, line: u32) -> R<(Place, Ty)> {
        let (base, ty) = self.object(name)?;
        let Some(elem) = ty.element() else {
            return internal(format!("`{name}` has no elements"));
        };
        let place = Place::Memory {
            base: Expr::Elem {
                base: Box::new(base),
                index: Box::new(self.word(index)?),
                stride: self.width(elem)? as u32,
                line,
            },
            offset: 0,
        };
        Ok((place, elem))
    }

    /// Reads a place of one word.
    fn read_word(place: Place) -> R<Expr> {
        match place {
            Place::Words(words) if words.len() == 1 => Ok(Expr::Get(words[0])),
            Place::Words(_) => internal("a value of several words where one is expected"),
            Place::Memory { base, offset } => Ok(base.load(offset)),
        }
    }

    /// Reads a place of `width` words.
    fn read(&mut self, place: Place, width: usize, out: &mut Vec<Stmt>) -> Vec<Expr> {
        match place {
            Place::Words(words) => words.into_iter().map(Expr::Get).collect(),
            Place::Memory { base, offset } => {
                let base = if width > 1 {
                    self.reusable(base, out)
                } else {
                    base
                };
                (0..width as i32)
                    .map(|i| base.clone().load(offset + 8 * i))
                    .collect()
            }
        }
    }

    /// An address that can be used more than once: worked out once, into a
    /// temporary, unless it costs nothing.
    fn reusable(&mut self, base: Expr, out: &mut Vec<Stmt>) -> Expr {
        if matches!(base, Expr::Addr(..) | Expr::Get(_)) {
            return base;
        }
        let t = self.word_local();
        out.push(Stmt::Set(t, base));
        Expr::Get(t)
    }

    /// Stores a value in a place. The values are evaluated before the address.
    fn assign(&mut self, place: Place, mut values: Vec<Expr>, out: &mut Vec<Stmt>) {
        match place {
            Place::Words(words) => {
                let overlaps = values.iter().enumerate().any(|(i, v)| {
                    let mut hit = false;
                    v.locals(&mut |l| hit |= words[..i].contains(&l));
                    hit
                });
                if overlaps {
                    self.hold_all(&mut values, out);
                }
                out.extend(words.into_iter().zip(values).map(|(l, v)| Stmt::Set(l, v)));
            }
            Place::Memory { base, offset } => {
                let base = if values.len() > 1 {
                    self.settle(&mut values, out);
                    self.reusable(base, out)
                } else {
                    base
                };
                out.extend(
                    values
                        .into_iter()
                        .enumerate()
                        .map(|(i, value)| Stmt::Store {
                            at: base.clone(),
                            offset: offset + 8 * i as i32,
                            value,
                        }),
                );
            }
        }
    }

    // ---- pending values ---------------------------------------------------

    /// Whether the expression means the same, and does nothing, no matter how
    /// many statements of the same expression run before it.
    fn is_fixed(&self, e: &Expr) -> bool {
        match e {
            Expr::Const(_)
            | Expr::Get(_)
            | Expr::Addr(..)
            | Expr::FnAddr(_)
            | Expr::Text(_)
            | Expr::Site => true,
            Expr::Load(at, _) => matches!(**at, Expr::Addr(l, _) if self.frozen[l]),
            Expr::Un(_, e) => self.is_fixed(e),
            Expr::Bin(_, l, r) | Expr::All(l, r) | Expr::Any(l, r) => {
                self.is_fixed(l) && self.is_fixed(r)
            }
            _ => false,
        }
    }

    /// Evaluates now, in order, every value that a later statement could affect.
    fn settle(&mut self, values: &mut [Expr], out: &mut Vec<Stmt>) {
        for v in values {
            if !self.is_fixed(v) {
                self.hold(v, out);
            }
        }
    }

    fn hold_all(&mut self, values: &mut [Expr], out: &mut Vec<Stmt>) {
        for v in values {
            if !matches!(v, Expr::Const(_)) {
                self.hold(v, out);
            }
        }
    }

    fn hold(&mut self, value: &mut Expr, out: &mut Vec<Stmt>) {
        let t = self.word_local();
        let value = std::mem::replace(value, Expr::Get(t));
        out.push(Stmt::Set(t, value));
    }

    // ---- statements -------------------------------------------------------

    fn block(&mut self, b: &'a Node, out: &mut Vec<Stmt>) -> R<()> {
        self.scopes.push(Vec::new());
        for s in &b.kids {
            self.stmt(s, out)?;
        }
        self.scopes.pop();
        Ok(())
    }

    fn nested_block(&mut self, b: &'a Node) -> R<Vec<Stmt>> {
        let mut out = Vec::new();
        self.block(b, &mut out)?;
        Ok(out)
    }

    fn declare(&mut self, name: &'a str, var: Var) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.push((name, var));
        }
    }

    fn stmt(&mut self, s: &'a Node, out: &mut Vec<Stmt>) -> R<()> {
        match s.kind {
            Kind::Let | Kind::LetMut => self.let_stmt(s, out)?,
            Kind::Assign => {
                let values = self.value(&s.kids[0], out)?;
                let (place, _) = self.named_place(&s.val)?;
                self.assign(place, values, out);
            }
            Kind::AssignIndex => {
                let values = self.value(&s.kids[1], out)?;
                let (place, _) = self.element(&s.val, &s.kids[0], self.line(s))?;
                self.assign(place, values, out);
            }
            Kind::If => {
                let cond = self.word(&s.kids[0])?;
                let yes = self.nested_block(&s.kids[1])?;
                let no = match s.kids.get(2) {
                    Some(e) if e.kind == Kind::If => {
                        let mut no = Vec::new();
                        self.stmt(e, &mut no)?;
                        no
                    }
                    Some(e) => self.nested_block(e)?,
                    None => Vec::new(),
                };
                out.push(Stmt::If(cond, yes, no));
            }
            Kind::While => {
                let cond = self.word(&s.kids[0])?;
                let body = self.nested_block(&s.kids[1])?;
                out.push(Stmt::Loop {
                    cond,
                    body,
                    next: Vec::new(),
                });
            }
            Kind::Return => self.return_stmt(s, out)?,
            Kind::Drop => {
                let owner = Self::read_word(self.named_place(&s.val)?.0)?;
                out.push(Stmt::Do(Expr::call(FREE, vec![owner])));
            }
            Kind::ExprStmt => {
                for value in self.value(&s.kids[0], out)? {
                    if !self.is_fixed(&value) {
                        out.push(Stmt::Do(value));
                    }
                }
            }
            other => return internal(format!("unexpected statement `{}`", other.name())),
        }
        Ok(())
    }

    fn let_stmt(&mut self, s: &'a Node, out: &mut Vec<Stmt>) -> R<()> {
        let init = &s.kids[1];
        let ty = type_of(s)?;
        let home = if let Ty::Arr(elem, len) = ty {
            Home::Block(self.array(init, *elem, len as usize, out)?)
        } else {
            let values = self.value(init, out)?;
            let words = self.words(ty)?;
            if words.len() != values.len() {
                return internal(format!("`{}` does not fit its value", s.val));
            }
            out.extend(words.iter().zip(values).map(|(&l, v)| Stmt::Set(l, v)));
            Home::Words(words)
        };
        self.declare(&s.val, Var { ty, home });
        Ok(())
    }

    /// Builds the array object `[a, b, c]` or `[value; n]` in a fresh block.
    fn array(&mut self, init: &'a Node, elem: Ty, len: usize, out: &mut Vec<Stmt>) -> R<Local> {
        let width = self.width(elem)?;
        let block = self.local(1 + len * width, false);
        let store = |offset: usize, value: Expr| Stmt::Store {
            at: Expr::Addr(block, 0),
            offset: offset as i32,
            value,
        };
        out.push(store(0, Expr::Const(len as i64)));
        if init.kind == Kind::ArrayRepeat {
            let mut values = self.value(&init.kids[0], out)?;
            if width > 1 {
                self.settle(&mut values, out);
            }
            for (i, value) in values.into_iter().enumerate() {
                out.push(Stmt::Fill {
                    local: block,
                    offset: 8 * (1 + i) as i32,
                    count: len,
                    step: 8 * width as i32,
                    value,
                });
            }
            return Ok(block);
        }
        for (k, e) in init.kids.iter().enumerate() {
            let values = self.value(e, out)?;
            for (i, value) in values.into_iter().enumerate() {
                out.push(store(8 * (1 + k * width + i), value));
            }
        }
        Ok(block)
    }

    fn return_stmt(&mut self, s: &'a Node, out: &mut Vec<Stmt>) -> R<()> {
        let Some(value) = s.kids.first() else {
            out.push(Stmt::Return(None));
            return Ok(());
        };
        let Some(at) = self.ret else {
            let value = self.word(value)?;
            out.push(Stmt::Return(Some(value)));
            return Ok(());
        };
        if value.kind == Kind::Call {
            // The callee stores the result where this function was told to.
            let mut args = self.arguments(value, out)?;
            args.push(Expr::Get(at));
            out.push(Stmt::Return(Some(Expr::call(&value.val, args))));
            return Ok(());
        }
        let values = self.value(value, out)?;
        let place = Place::Memory {
            base: Expr::Get(at),
            offset: 0,
        };
        self.assign(place, values, out);
        out.push(Stmt::Return(None));
        Ok(())
    }

    // ---- expressions ------------------------------------------------------

    /// An expression of one word.
    fn word(&mut self, n: &'a Node) -> R<Expr> {
        Ok(match n.kind {
            Kind::Int => Expr::Const(int_literal(&n.val)?),
            Kind::Bool => Expr::Const(i64::from(n.val == "true")),
            Kind::Str => Expr::Text(n.val.clone()),
            Kind::Var => self.variable_word(&n.val)?,
            Kind::Index => {
                let (place, _) = self.element(&n.val, &n.kids[0], self.line(n))?;
                Self::read_word(place)?
            }
            Kind::Ref => self.object(&n.kids[0].val)?.0,
            Kind::Unary => {
                let x = self.word(&n.kids[0])?;
                match (n.val.as_str(), x) {
                    ("-", Expr::Const(v)) => Expr::Const(v.wrapping_neg()),
                    ("-", x) => Expr::Un(Un::Neg, Box::new(x)),
                    (_, x) => Expr::Un(Un::Not, Box::new(x)),
                }
            }
            Kind::Binary => {
                let l = Box::new(self.word(&n.kids[0])?);
                let r = Box::new(self.word(&n.kids[1])?);
                match n.val.as_str() {
                    "&&" => Expr::All(l, r),
                    "||" => Expr::Any(l, r),
                    op @ ("/" | "%") => Expr::Div {
                        remainder: op == "%",
                        lhs: l,
                        rhs: r,
                        line: self.line(n),
                    },
                    op => Expr::Bin(binary_op(op)?, l, r),
                }
            }
            _ => {
                let mut before = Vec::new();
                let mut values = self.value(n, &mut before)?;
                match (values.pop(), values.is_empty()) {
                    (Some(v), true) => v.after(before),
                    _ => return internal(format!("`{}` is not one word", n.kind.name())),
                }
            }
        })
    }

    /// Any expression, as one expression per word. Statements that have to run
    /// before those are pushed to `out`.
    fn value(&mut self, n: &'a Node, out: &mut Vec<Stmt>) -> R<Vec<Expr>> {
        match n.kind {
            Kind::Call => self.call(n, out),
            Kind::StructLit => self.values(n.kids.iter().map(|f| &f.kids[0]), out),
            Kind::Var => {
                let (place, ty) = self.named_place(&n.val)?;
                if let Ty::Arr(..) = ty {
                    return Ok(vec![self.object(&n.val)?.0]);
                }
                let width = self.width(ty)?;
                Ok(self.read(place, width, out))
            }
            Kind::Index => {
                let (place, ty) = self.element(&n.val, &n.kids[0], self.line(n))?;
                let width = self.width(ty)?;
                Ok(self.read(place, width, out))
            }
            _ => Ok(vec![self.word(n)?]),
        }
    }

    /// Several expressions, evaluated in order, as the list of all their words.
    fn values(
        &mut self,
        nodes: impl Iterator<Item = &'a Node>,
        out: &mut Vec<Stmt>,
    ) -> R<Vec<Expr>> {
        let mut done: Vec<Expr> = Vec::new();
        for n in nodes {
            let mut before = Vec::new();
            let words = self.value(n, &mut before)?;
            if !before.is_empty() {
                self.settle(&mut done, out);
                out.append(&mut before);
            }
            done.extend(words);
        }
        Ok(done)
    }

    fn arguments(&mut self, call: &'a Node, out: &mut Vec<Stmt>) -> R<Vec<Expr>> {
        self.values(call.kids.iter(), out)
    }

    fn call(&mut self, n: &'a Node, out: &mut Vec<Stmt>) -> R<Vec<Expr>> {
        let Some((_, ret)) = self.sigs.fn_types(&n.val) else {
            return internal(format!("unknown function `{}`", n.val));
        };
        let mut args = self.arguments(n, out)?;
        if check::is_builtin(&n.val) {
            return self.builtin(n, args, ret, out);
        }
        match self.width(ret)? {
            0 => {
                out.push(Stmt::Do(Expr::call(&n.val, args)));
                Ok(Vec::new())
            }
            1 => Ok(vec![Expr::call(&n.val, args)]),
            width => {
                let block = self.local(width, true);
                args.push(Expr::Addr(block, 0));
                out.push(Stmt::Do(Expr::call(&n.val, args)));
                Ok((0..width as i32)
                    .map(|i| Expr::Addr(block, 0).load(8 * i))
                    .collect())
            }
        }
    }

    /// A function of the language: a few words of code in place, a routine of
    /// the runtime stubs, or a function of the prelude.
    fn builtin(
        &mut self,
        n: &'a Node,
        mut args: Vec<Expr>,
        ret: Ty,
        out: &mut Vec<Stmt>,
    ) -> R<Vec<Expr>> {
        let mut next = || match args.is_empty() {
            true => internal(format!("`{}` is missing an argument", n.val)),
            false => Ok(args.remove(0)),
        };
        let result = match n.val.as_str() {
            "len" | "__peek" => next()?.load(0),
            // The word a one-word value is made of.
            "__word" => next()?,
            "__peek8" => Expr::LoadByte(Box::new(next()?), 0),
            "byte_at" => Expr::Byte {
                base: Box::new(next()?),
                index: Box::new(next()?),
                line: self.line(n),
            },
            "__poke" => {
                let Place::Memory { base, offset } = split_offset(next()?) else {
                    return internal("not an address");
                };
                out.push(Stmt::Store {
                    at: base,
                    offset,
                    value: next()?,
                });
                return Ok(Vec::new());
            }
            "__poke8" => {
                out.push(Stmt::StoreByte {
                    at: next()?,
                    value: next()?,
                });
                return Ok(Vec::new());
            }
            name => {
                let callee = match runtime_routine(name) {
                    Some(rt) => Callee::Rt(rt),
                    None => Callee::Fn(prelude_name(name).unwrap_or(name).to_string()),
                };
                Expr::Call(callee, args)
            }
        };
        if ret == Ty::Unit {
            out.push(Stmt::Do(result));
            return Ok(Vec::new());
        }
        Ok(vec![result])
    }
}

/// An address with a constant added to it as a base and an offset.
fn split_offset(address: Expr) -> Place {
    match address.load(0) {
        Expr::Load(base, offset) => Place::Memory {
            base: *base,
            offset,
        },
        other => Place::Memory {
            base: other,
            offset: 0,
        },
    }
}

/// The builtins that are routines of the runtime stubs.
fn runtime_routine(name: &str) -> Option<Rt> {
    Some(match name {
        "__system" => Rt::System,
        "__heap" => Rt::Heap,
        _ => return None,
    })
}
