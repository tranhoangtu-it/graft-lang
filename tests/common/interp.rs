//! Reference interpreter: runs the checked tree directly with the documented
//! semantics. Compiled code is tested against it as an independent oracle: it shares
//! the parser and the checker with the compiler, but nothing of what comes after
//! them, and has its own version of every library function.
//!
//! A borrow is the place of the value it borrows. Everything else is a value of its
//! own, so moving and copying are the same thing here, and nothing is ever freed.
//!
//! A chain of functions such as `v.map(f).filter(g)` gives its values when it is asked for them
//! and works nothing out before. Where a list has to be, it is asked for all of them.
#![allow(dead_code)]

mod chains;
mod library;
mod lists;
mod values;
mod whole;

use std::collections::HashMap;
use std::rc::Rc;

use graft::ast::{is_value, members, Kind, Node};
use graft::types::Ty;

use super::Ran;
use chains::Source;
use values::{Place, Step, Val};

/// Why the normal order of things ends.
pub enum Stop {
    /// A runtime error, with everything the program reports.
    Trap(String),
    /// `exit`, or `main` returning an error.
    Exit(i32, String),
    /// More steps, deeper calls or larger values than this interpreter is made for.
    Limit,
    Return(Val),
    /// Out of the loop with this name, or the innermost for an empty one, with its value.
    Break(String, Val),
    Continue(String),
}

type R<T> = Result<T, Stop>;

/// An argument: a value, or the place of what is borrowed.
#[derive(Clone)]
pub enum Arg {
    Val(Val),
    At(Place),
}

const STEP_LIMIT: u64 = 2_000_000;
const MAX_CALL_DEPTH: usize = 200;
/// Parts of one value. Here copies share them, in a compiled program they do not.
const MAX_PARTS: usize = 1 << 16;

pub struct Machine<'a> {
    fns: HashMap<&'a str, &'a Node>,
    consts: HashMap<&'a str, &'a Node>,
    structs: HashMap<&'a str, &'a Node>,
    enums: HashMap<&'a str, &'a Node>,
    slots: Vec<Val>,
    /// The variables of the running function, the innermost last.
    vars: Vec<(String, Place)>,
    out: Vec<u8>,
    err: String,
    steps: u64,
    /// Names of the functions being run, the current one last.
    running: Vec<&'a str>,
    lambdas: Vec<Lambda<'a>>,
    /// The name of the loop that comes next.
    label: &'a str,
    /// The slots below this stay: a chain that left the function or the block it was made in
    /// may still look at them.
    kept_slots: usize,
    /// Whether what a variable, an argument or a result holds can be a chain that has not been
    /// asked yet, as it is in Rust. In a program written as Graft it is a list by then.
    keeps_chains: bool,
}

/// A lambda with the variables around it and the function it is in. As a value it is a
/// function called `|` and its number.
struct Lambda<'a> {
    node: &'a Node,
    around: Vec<(String, Place)>,
    function: &'a str,
}

/// Returns (stdout, exit code), or `None` when the program runs past the step limit.
pub fn interpret(items: &[Node]) -> Option<(String, i32)> {
    interpret_full(items).map(|ran| (ran.out, ran.code))
}

/// Like `interpret`, with what the program reports as errors. The lines are the
/// ones the parser noted, in a file called `test.gft`.
pub fn interpret_full(items: &[Node]) -> Option<Ran> {
    run(items, false)
}

/// Like `interpret_full` for a program whose text is Rust: a chain goes on being one until
/// something collects it, also in a variable, as an argument and as a result. Of a program that
/// collects one on the way there, the tree says no longer that it did, unless the type of a
/// variable is written: `let all: Vec<_> = .. .collect();`.
pub fn interpret_rust(items: &[Node]) -> Option<Ran> {
    run(items, true)
}

fn run(items: &[Node], keeps_chains: bool) -> Option<Ran> {
    let of = |kind: Kind| -> HashMap<&str, &Node> {
        let items = items.iter().filter(|i| i.kind == kind);
        items.map(|i| (i.val.as_str(), i)).collect()
    };
    let mut m = Machine {
        fns: of(Kind::Fn),
        consts: of(Kind::Const),
        structs: of(Kind::Struct),
        enums: of(Kind::Enum),
        slots: Vec::new(),
        vars: Vec::new(),
        out: Vec::new(),
        err: String::new(),
        steps: 0,
        running: Vec::new(),
        lambdas: Vec::new(),
        label: "",
        kept_slots: 0,
        keeps_chains,
    };
    let main = m.fns["main"];
    let (more, code) = match m.call(main, Vec::new()) {
        Ok(Val::Variant(name, _, holds)) if &*name == "err" => {
            let mut why = b"error: ".to_vec();
            holds[0].show(&mut why, false);
            (String::from_utf8_lossy(&why).into_owned() + "\n", 1)
        }
        Ok(_) => (String::new(), 0),
        Err(Stop::Trap(err)) => (err, 101),
        Err(Stop::Exit(code, err)) => (err, code),
        Err(Stop::Limit) => return None,
        Err(_) => panic!("interpreter: a jump out of `main`"),
    };
    Some(Ran {
        out: String::from_utf8_lossy(&m.out).into_owned(),
        err: m.err + &more,
        code,
    })
}

fn last_part(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

fn whole_number(text: &str) -> i64 {
    let digits = match text.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => text.parse(),
    };
    digits.expect("a whole number") as i64
}

impl<'a> Machine<'a> {
    /// A runtime error at the line of `n`.
    fn trap<T>(&self, reason: &str, n: &Node) -> R<T> {
        let function = self.running.last().expect("a running function");
        Err(Stop::Trap(format!(
            "error: {reason}\n  at test.gft:{} in {function}\n",
            n.line.get()
        )))
    }

    fn in_range(&self, index: i64, len: usize, n: &Node) -> R<usize> {
        match usize::try_from(index).ok().filter(|&i| i < len) {
            Some(i) => Ok(i),
            None => self.trap(
                &format!("index {index} is out of range for length {len}"),
                n,
            ),
        }
    }

    fn tick(&mut self) -> R<()> {
        self.steps += 1;
        if self.steps > STEP_LIMIT {
            return Err(Stop::Limit);
        }
        Ok(())
    }

    fn not_too_large(&self, v: &Val) -> R<()> {
        match v.is_within(&mut { MAX_PARTS }) {
            true => Ok(()),
            false => Err(Stop::Limit),
        }
    }

    // ---- places -----------------------------------------------------------

    /// Lets go of the slots from `mark` on.
    fn release(&mut self, mark: usize) {
        self.slots.truncate(mark.max(self.kept_slots));
    }

    /// The same at the end of what gave `result`, which can be a chain that looks at them.
    fn release_after(&mut self, mark: usize, result: &Val) {
        if holds_chain(result) {
            self.kept_slots = self.slots.len();
        }
        self.release(mark);
    }

    fn new_place(&mut self, v: Val) -> Place {
        self.slots.push(v);
        Place {
            slot: self.slots.len() - 1,
            path: Vec::new(),
        }
    }

    pub fn read(&self, p: &Place) -> &Val {
        p.path
            .iter()
            .fold(&self.slots[p.slot], |v, step| v.step(step))
    }

    pub fn at(&mut self, p: &Place) -> &mut Val {
        p.path
            .iter()
            .fold(&mut self.slots[p.slot], |v, step| v.step_mut(step))
    }

    /// The place a path such as `p.a.x` names, if it starts with a variable.
    fn variable(&self, path: &str) -> Option<Place> {
        let mut parts = path.split('.');
        let name = parts.next()?;
        let (_, start) = self.vars.iter().rev().find(|(n, _)| n == name)?;
        Some(parts.fold(start.clone(), |p, f| p.then(Step::Field(f.to_string()))))
    }

    /// Where the value of an expression is; one that is nowhere yet gets a slot.
    fn place(&mut self, n: &'a Node) -> R<Place> {
        match n.kind {
            Kind::Ref => return self.place(&n.kids[0]),
            Kind::Unary if n.val == "*" => return self.place(&n.kids[0]),
            Kind::Call if is_opened(n) => return self.place(&n.kids[0]),
            Kind::Var => {
                if let Some(p) = self.variable(&n.val) {
                    return Ok(p);
                }
                if let Some((constant, fields)) = n.val.split_once('.') {
                    if n.target.get().is_some() {
                        let value = self.named(n, constant)?;
                        let start = self.new_place(value);
                        let fields = fields.split('.').map(|f| Step::Field(f.to_string()));
                        return Ok(fields.fold(start, |p, step| p.then(step)));
                    }
                }
            }
            Kind::Field => {
                let base = self.place(&n.kids[0])?;
                let fields = n.val.split('.').map(|f| Step::Field(f.to_string()));
                return Ok(fields.fold(base, |p, step| p.then(step)));
            }
            Kind::Index if n.kids[1].kind == Kind::Range => {
                let base = self.place(&n.kids[0])?;
                let part = self.part(&base, &n.kids[1], n)?;
                return Ok(self.new_place(part));
            }
            Kind::Index => {
                let base = self.place(&n.kids[0])?;
                let index = self.eval(&n.kids[1])?;
                let is_new = match self.read(&base) {
                    Val::Map(m) => !m.iter().any(|(k, _)| k.same(&index)),
                    _ => false,
                };
                let is_fresh = matches!(n.target.get(), Some(Ty::Named("fresh entry", _)));
                if is_new && is_fresh {
                    if let Some(start) = n.ty.get().and_then(|t| self.start_of(t)) {
                        self.set_entry(&base, index.clone(), start);
                    }
                }
                return match self.read(&base) {
                    Val::Str(b) => {
                        let at = self.in_range(index.int(), b.len(), n)?;
                        let byte = Val::Int(i64::from(b[at]));
                        Ok(self.new_place(byte))
                    }
                    Val::Map(m) => match m.iter().position(|(k, _)| k.same(&index)) {
                        Some(i) => Ok(base.then(Step::Value(i))),
                        None => {
                            let mut key = Vec::new();
                            index.show(&mut key, true);
                            let key = String::from_utf8_lossy(&key).into_owned();
                            self.trap(&library::missing_key(&key), n)
                        }
                    },
                    list => {
                        let at = self.in_range(index.int(), list.items().len(), n)?;
                        Ok(base.then(Step::Item(at)))
                    }
                };
            }
            _ => {}
        }
        let value = self.eval(n)?;
        Ok(self.new_place(value))
    }

    /// `base[from..to]`
    fn part(&mut self, base: &Place, range: &'a Node, n: &'a Node) -> R<Val> {
        let mut ends = Vec::new();
        for e in &range.kids {
            ends.push(self.eval(e)?.int());
        }
        let len = match self.read(base) {
            Val::Str(s) => s.len(),
            list => list.items().len(),
        };
        let through = i64::from(range.val.contains('='));
        let (from, to) = match (range.val.as_str(), ends.as_slice()) {
            ("a..", [from]) => (*from, len as i64),
            (_, [to]) => (0, to + through),
            (_, [from, to]) => (*from, to + through),
            other => panic!("interpreter: a range {other:?}"),
        };
        let (from, to) = self.bounds(&[Val::Int(from), Val::Int(to)], len, n)?;
        Ok(match self.read(base) {
            Val::Str(s) => Val::bytes(s[from..to].to_vec()),
            list => Val::list(list.items()[from..to].to_vec()),
        })
    }

    /// What an entry of a map holds that is added because it is about to change.
    fn start_of(&self, ty: Ty) -> Option<Val> {
        Some(match ty {
            Ty::I64 => Val::Int(0),
            Ty::F64 => Val::Float(0.0),
            Ty::Bool => Val::Bool(false),
            Ty::String => Val::text(""),
            Ty::Vec(_) | Ty::Named("deque" | "heap", _) => Val::list(Vec::new()),
            Ty::Named("set", _) => Val::set(Vec::new()),
            Ty::Named("big", _) => Val::Big(Val::Int(0).whole()),
            Ty::Named("map", _) => Val::Map(Rc::new(Vec::new())),
            Ty::Named(name, types) if name.starts_with('(') => {
                let values = types.iter().map(|t| self.start_of(*t));
                Val::tuple(values.collect::<Option<Vec<Val>>>()?)
            }
            Ty::Named(name, types) => {
                let item = self.structs.get(name)?;
                let names: Vec<&str> = graft::ast::type_params(item)
                    .iter()
                    .map(|p| p.val.as_str())
                    .collect();
                let mut fields = Vec::new();
                for f in members(item) {
                    let ty = f.kids[0].ty.get().or_else(|| Ty::parse(&f.kids[0].val))?;
                    let ty = ty.map(&mut |t| match t {
                        Ty::Named(n, []) => {
                            let at = names.iter().position(|p| *p == n)?;
                            types.get(at).copied()
                        }
                        _ => None,
                    });
                    fields.push((f.val.clone(), self.start_of(ty)?));
                }
                Val::Struct(Rc::from(last_part(name)), Rc::new(fields))
            }
            _ => return None,
        })
    }

    // ---- calls ------------------------------------------------------------

    fn call(&mut self, f: &'a Node, args: Vec<Arg>) -> R<Val> {
        self.tick()?;
        if self.running.len() >= MAX_CALL_DEPTH {
            return Err(Stop::Limit);
        }
        let mark = self.slots.len();
        let mut vars = Vec::with_capacity(args.len());
        for (p, a) in f.kids[0].kids.iter().zip(args) {
            let place = match a {
                Arg::Val(v) => self.new_place(v),
                Arg::At(place) => place,
            };
            vars.push((p.val.clone(), place));
        }
        let outer = std::mem::replace(&mut self.vars, vars);
        self.running.push(&f.val);
        let result = match self.block(&f.kids[3]) {
            Ok(_) => Val::Unit,
            Err(Stop::Return(v)) => v,
            Err(stop) => return Err(stop),
        };
        self.running.pop();
        self.vars = outer;
        self.release_after(mark, &result);
        Ok(result)
    }

    /// Calls a function by its full name with values, as the library does with the
    /// functions it is given.
    fn call_value(&mut self, name: &str, args: Vec<Val>) -> R<Val> {
        let answer = self.call_function(name, args.into_iter().map(Arg::Val).collect())?;
        self.collected(answer)
    }

    fn call_function(&mut self, name: &str, args: Vec<Arg>) -> R<Val> {
        match name.strip_prefix('|') {
            Some(number) => self.call_lambda(number.parse().expect("a number"), args),
            None => self.call(self.fns[name], args),
        }
    }

    fn call_lambda(&mut self, number: usize, args: Vec<Arg>) -> R<Val> {
        self.tick()?;
        if self.running.len() >= MAX_CALL_DEPTH {
            return Err(Stop::Limit);
        }
        let mark = self.slots.len();
        let Lambda {
            node,
            around,
            function,
        } = &self.lambdas[number];
        let (node, function) = (*node, *function);
        let outer = std::mem::replace(&mut self.vars, around.clone());
        self.running.push(function);
        let (body, binds) = node.kids.split_last().expect("a body");
        for (b, a) in binds.iter().zip(args) {
            let place = match a {
                Arg::Val(v) => self.new_place(v),
                Arg::At(place) => place,
            };
            self.bind(&b.val, place, node)?;
        }
        let result = match self.block(body) {
            Ok(v) => v,
            Err(Stop::Return(v)) => v,
            Err(stop) => return Err(stop),
        };
        self.running.pop();
        self.vars = outer;
        self.release_after(mark, &result);
        Ok(result)
    }

    fn call_node(&mut self, n: &'a Node) -> R<Val> {
        let written = n.val.trim_start_matches('.');
        // A function value, unless it is a method that is called like a variable.
        let value = match self.variable(&n.val) {
            Some(p) => match self.read(&p) {
                Val::Fn(name) => Some(name.clone()),
                _ => None,
            },
            None => None,
        };
        let target = match (value, n.target.get()) {
            (Some(name), _) => name,
            (None, Some(Ty::Named(name, _))) => name.to_string(),
            _ => written.to_string(),
        };
        if let Some(number) = target.strip_prefix('|') {
            let mut args = Vec::with_capacity(n.kids.len());
            for a in &n.kids {
                args.push(Arg::Val(self.eval(a)?));
            }
            let result = self.call_lambda(number.parse().expect("a number"), args)?;
            return self.kept(result);
        }
        let user = self.fns.get(target.as_str()).copied();
        let name = last_part(&target);
        let mut args = Vec::with_capacity(n.kids.len());
        for (i, a) in n.kids.iter().enumerate() {
            let borrowed = match user {
                Some(f) => f.kids[0].kids[i].kids[0].val.starts_with('&'),
                None => {
                    let looks = library::changes_first(&target) || library::lends_first(&target);
                    a.kind == Kind::Ref || i == 0 && looks
                }
            };
            let is_asked = user.is_none() && chains::takes_chain(name, i);
            let is_list = user.is_some_and(|f| f.kids[0].kids[i].kids[0].val.starts_with("&["));
            args.push(if borrowed {
                let place = self.place(a)?;
                match self.read(&place) {
                    Val::Range(..) | Val::Set(_) | Val::Map(_) if is_list => {
                        let list = Val::list(self.read(&place).listed());
                        Arg::At(self.new_place(list))
                    }
                    _ => Arg::At(place),
                }
            } else if is_asked {
                Arg::Val(self.lazy(a)?)
            } else if user.is_some() {
                Arg::Val(self.kept_value(a)?)
            } else {
                Arg::Val(self.eval(a)?)
            });
        }
        if let Some(f) = user {
            return self.call(f, args);
        }
        if let Some(v) = self.variant(&target, &args) {
            return Ok(v);
        }
        self.tick()?;
        let changed = match args.first() {
            Some(Arg::At(place)) => Some(place.clone()),
            _ => None,
        };
        let result = self.library(&target, args, n)?;
        if let Some(place) = changed.filter(|_| library::changes_first(&target)) {
            self.not_too_large(self.read(&place))?;
        }
        if let Val::Str(_) = result {
            self.not_too_large(&result)?;
        }
        Ok(result)
    }

    /// A value of an enum from the full name of its variant.
    fn variant(&self, full: &str, args: &[Arg]) -> Option<Val> {
        let (owner, name) = full.rsplit_once("::")?;
        let holds = || args.iter().map(|a| self.value(a)).collect::<Vec<_>>();
        let at = match (owner, name) {
            ("option", "none") | ("result", "ok") => 0,
            ("option", "some") | ("result", "err") | ("Ordering", "Equal") => 1,
            ("Ordering", "Less") | ("Reverse", "Reverse") => 0,
            ("Ordering", "Greater") => 2,
            _ => {
                let variants = members(self.enums.get(owner)?);
                variants.iter().position(|v| v.val == name)?
            }
        };
        let names = self.names_inside(owner, at);
        let name = match names.is_empty() {
            true => name.to_string(),
            false => format!("{name}{{{}}}", names.join(",")),
        };
        let name = name.as_str();
        let mut holds = holds();
        if full == "result::ok" && holds.is_empty() {
            holds.push(Val::Unit);
        }
        Some(Val::variant(name, at, holds))
    }

    /// The names of the values of a variant, if they have some.
    fn names_inside(&self, owner: &str, at: usize) -> Vec<&'a str> {
        let Some(item) = self.enums.get(owner) else {
            return Vec::new();
        };
        let named = members(item)[at].kids.iter();
        named
            .filter(|k| k.kind == Kind::Param)
            .map(|k| k.val.as_str())
            .collect()
    }

    fn value(&self, a: &Arg) -> Val {
        match a {
            Arg::Val(v) => v.clone(),
            Arg::At(p) => self.read(p).clone(),
        }
    }

    // ---- statements -------------------------------------------------------

    /// Runs a block and gives its value, if it has one.
    fn block(&mut self, b: &'a Node) -> R<Val> {
        let (slots, vars) = (self.slots.len(), self.vars.len());
        let mut last = Val::Unit;
        for s in &b.kids {
            last = self.stmt(s)?;
        }
        self.release_after(slots, &last);
        self.vars.truncate(vars);
        Ok(last)
    }

    fn declare(&mut self, name: &str, v: Val) {
        let place = self.new_place(v);
        self.vars.push((name.to_string(), place));
    }

    /// Gives a place a name, or the parts of a tuple theirs.
    fn bind(&mut self, names: &str, place: Place, n: &Node) -> R<()> {
        if let Some(inside) = names.strip_prefix('[').and_then(|n| n.strip_suffix(']')) {
            let parts = pieces(inside);
            let count = self.read(&place).items().len();
            if count != parts.len() {
                let names = parts.len();
                let why =
                    format!("the list has {count} element(s), and there are names for {names}");
                return self.trap(&why, n);
            }
            for (i, part) in parts.into_iter().enumerate() {
                self.bind(part, place.then(Step::Item(i)), n)?;
            }
            return Ok(());
        }
        let Some(inside) = names.strip_prefix('(').and_then(|n| n.strip_suffix(')')) else {
            let name = names.trim_start_matches("mut ");
            self.vars.push((name.to_string(), place));
            return Ok(());
        };
        for (i, part) in pieces(inside).into_iter().enumerate() {
            self.bind(part, place.then(Step::Field(i.to_string())), n)?;
        }
        Ok(())
    }

    fn stmt(&mut self, s: &'a Node) -> R<Val> {
        self.tick()?;
        match s.kind {
            // Another name for the place, or a copy when the checker says so.
            Kind::Let | Kind::LetMut | Kind::LetTuple
                if matches!(s.ty.get(), Some(Ty::Ref(..) | Ty::Slice(..))) =>
            {
                let place = self.place(&s.kids[1])?;
                self.bind(&s.val, place, s)?;
            }
            Kind::Let | Kind::LetMut | Kind::LetTuple => {
                let v = match s.kids[0].val.as_str() {
                    "" | "_" => self.kept_value(&s.kids[1])?,
                    _ => self.eval(&s.kids[1])?,
                };
                let v = match v {
                    // One that can change is asked for its numbers, which are gone then.
                    Val::Range(..) if s.kind == Kind::LetMut && self.keeps_chains => {
                        Source::of(v).value()
                    }
                    v => v,
                };
                self.not_too_large(&v)?;
                let place = self.new_place(v);
                self.bind(&s.val, place, s)?;
            }
            Kind::AssignTuple => {
                let (value, targets) = s.kids.split_last().expect("a value");
                let v = self.eval(value)?;
                self.not_too_large(&v)?;
                for (i, t) in targets.iter().enumerate() {
                    self.store(t, v.step(&Step::Field(i.to_string())).clone())?;
                }
            }
            Kind::Assign => {
                let v = self.lazy(&s.kids[0])?;
                let place = self.variable(&s.val).expect("a variable");
                let v = match self.read(&place) {
                    Val::Chain(_) => v,
                    _ => self.collected(v)?,
                };
                self.not_too_large(&v)?;
                *self.at(&place) = v;
            }
            Kind::AssignIndex => self.assign(s)?,
            Kind::If | Kind::Match => return self.lazy(s),
            Kind::Labeled => {
                self.label = &s.val;
                return self.stmt(&s.kids[0]);
            }
            Kind::While => {
                let label = std::mem::take(&mut self.label);
                while self.eval(&s.kids[0])?.truth() {
                    self.tick()?;
                    if !self.round(&s.kids[1], label)? {
                        break;
                    }
                }
            }
            Kind::ForRange | Kind::ForThrough => {
                let label = std::mem::take(&mut self.label);
                let from = self.eval(&s.kids[0])?.int();
                let to = self.eval(&s.kids[1])?.int();
                // As wide as it takes to count one further than the last number.
                let end = i128::from(to) + i128::from(s.kind == Kind::ForThrough);
                for i in (i128::from(from)..end).map(|i| i as i64) {
                    self.tick()?;
                    let (slots, vars) = (self.slots.len(), self.vars.len());
                    self.declare(&s.val, Val::Int(i));
                    let more = self.round(&s.kids[2], label)?;
                    self.release(slots);
                    self.vars.truncate(vars);
                    if !more {
                        break;
                    }
                }
            }
            Kind::ForEach => self.for_each(s)?,
            Kind::Break => {
                let v = match s.kids.first() {
                    Some(e) => self.eval(e)?,
                    None => Val::Unit,
                };
                return Err(Stop::Break(s.val.clone(), v));
            }
            Kind::Continue => return Err(Stop::Continue(s.val.clone())),
            Kind::Return => {
                let v = match s.kids.first() {
                    Some(e) => self.kept_value(e)?,
                    None => Val::Unit,
                };
                return Err(Stop::Return(v));
            }
            Kind::ExprStmt => {
                // A chain nobody asks does nothing.
                let slots = self.slots.len();
                self.lazy(&s.kids[0])?;
                self.release(slots);
            }
            _ if is_value(s) => return self.lazy(s),
            other => panic!("interpreter: unexpected statement {}", other.name()),
        }
        Ok(Val::Unit)
    }

    /// Runs the body of a loop once and says whether the loop goes on.
    fn round(&mut self, body: &'a Node, label: &str) -> R<bool> {
        let is_this = |name: &str| name.is_empty() || name == label;
        let (slots, vars) = (self.slots.len(), self.vars.len());
        let go_on = match self.block(body) {
            Ok(_) => true,
            Err(Stop::Continue(name)) if is_this(&name) => true,
            Err(Stop::Break(name, _)) if is_this(&name) => false,
            Err(stop) => return Err(stop),
        };
        self.release(slots);
        self.vars.truncate(vars);
        Ok(go_on)
    }

    fn for_each(&mut self, s: &'a Node) -> R<()> {
        let label = std::mem::take(&mut self.label);
        let mark = self.slots.len();
        let head = &s.kids[0];
        let mut items = match head.kind {
            Kind::Call if !is_opened(head) => {
                let value = self.lazy(head)?;
                self.new_place(value)
            }
            _ => self.place(head)?,
        };
        if let Val::Chain(_) = self.read(&items) {
            let chain = Source::of(self.read(&items).clone());
            self.for_asked(&chain, s, label)?;
            self.release(mark);
            return Ok(());
        }
        if !lends(s) {
            items = self.new_place(self.read(&items).clone());
        }
        let is_map = matches!(self.read(&items), Val::Map(_));
        let count = match self.read(&items) {
            Val::Map(m) => m.len(),
            Val::Str(b) => b.len(),
            Val::Range(_, _, count) => *count as usize,
            Val::Set(v) => v.len(),
            list => list.items().len(),
        };
        // Written with `.enumerate()`, which counts the entries of a map as well.
        let is_counted = s.val.ends_with(',');
        let mut names = pieces(s.val.trim_end_matches(','));
        let mut position = None;
        if is_counted && is_map {
            position = Some(names.remove(0));
        }
        if let ([both], true) = (&names[..], is_map) {
            if let Some(inside) = both.strip_prefix('(').and_then(|n| n.strip_suffix(')')) {
                names = pieces(inside);
            }
        }
        for i in 0..count {
            self.tick()?;
            let (slots, vars) = (self.slots.len(), self.vars.len());
            let byte = match self.read(&items) {
                Val::Str(b) => Some(Val::Int(i64::from(b[i]))),
                Val::Range(from, step, _) => Some(Val::Int(from + step * i as i64)),
                _ => None,
            };
            let element = match byte {
                Some(byte) => self.new_place(byte),
                None if is_map => items.then(Step::Key(i)),
                None => items.then(Step::Item(i)),
            };
            if let Some(position) = position {
                let place = self.new_place(Val::Int(i as i64));
                self.bind(position, place, s)?;
            }
            if let [first, second] = names[..] {
                let (first_place, second_place) = if is_map {
                    (element, items.then(Step::Value(i)))
                } else {
                    (self.new_place(Val::Int(i as i64)), element)
                };
                self.bind(first, first_place, s)?;
                self.bind(second, second_place, s)?;
            } else if is_map {
                // One name for the whole entry.
                let parts = [element, items.then(Step::Value(i))];
                let mut numbered = parts.iter().zip(["0", "1"]);
                let entry = numbered
                    .by_ref()
                    .map(|(part, name)| (name.to_string(), self.read(part).clone()));
                let entry = Val::Struct("(,)".into(), Rc::new(entry.collect()));
                let place = self.new_place(entry);
                self.bind(names[0], place, s)?;
            } else {
                self.bind(names[0], element, s)?;
            }
            let more = self.round(&s.kids[1], label)?;
            self.release(slots);
            self.vars.truncate(vars);
            if !more {
                break;
            }
        }
        self.release(mark);
        Ok(())
    }

    /// A loop over a chain, which is asked for a value before each round.
    fn for_asked(&mut self, chain: &Source, s: &'a Node, label: &str) -> R<()> {
        let names = pieces(&s.val);
        let mut at = 0;
        while let Some(x) = self.next(chain)? {
            let (slots, vars) = (self.slots.len(), self.vars.len());
            let element = self.new_place(x);
            if let [first, second] = names[..] {
                let count = self.new_place(Val::Int(at));
                self.bind(first, count, s)?;
                self.bind(second, element, s)?;
            } else {
                self.bind(names[0], element, s)?;
            }
            at += 1;
            let more = self.round(&s.kids[1], label)?;
            self.release(slots);
            self.vars.truncate(vars);
            if !more {
                break;
            }
        }
        Ok(())
    }

    /// `place = value;` and `place op= value;`: the value comes first.
    fn assign(&mut self, s: &'a Node) -> R<()> {
        let mark = self.slots.len();
        let target = &s.kids[0];
        if !s.val.is_empty() {
            let place = self.place(target)?;
            let old = self.read(&place).clone();
            let value = self.eval(&s.kids[1])?;
            let new = self.operation(&s.val, old, value, s)?;
            self.not_too_large(&new)?;
            *self.at(&place) = new;
            self.release(mark);
            return Ok(());
        }
        let value = self.eval(&s.kids[1])?;
        self.not_too_large(&value)?;
        self.store(target, value)
    }

    /// Gives a place a new value.
    fn store(&mut self, target: &'a Node, value: Val) -> R<()> {
        let mark = self.slots.len();
        if target.kind == Kind::Index {
            let base = self.place(&target.kids[0])?;
            if matches!(self.read(&base), Val::Map(_)) {
                let key = self.eval(&target.kids[1])?;
                self.set_entry(&base, key, value);
                self.release(mark);
                return Ok(());
            }
            let index = self.eval(&target.kids[1])?.int();
            let len = self.read(&base).items().len();
            let at = self.in_range(index, len, target)?;
            *self.at(&base.then(Step::Item(at))) = value;
        } else {
            let place = self.place(target)?;
            *self.at(&place) = value;
        }
        self.release(mark);
        Ok(())
    }

    // ---- expressions ------------------------------------------------------

    /// The value of an expression, which of a chain is the list of all its values.
    fn eval(&mut self, n: &'a Node) -> R<Val> {
        let v = self.lazy(n)?;
        self.collected(v)
    }

    /// The value for a variable, an argument or a result.
    fn kept_value(&mut self, n: &'a Node) -> R<Val> {
        let v = self.lazy(n)?;
        self.kept(v)
    }

    fn kept(&mut self, v: Val) -> R<Val> {
        match self.keeps_chains {
            true => Ok(v),
            false => self.collected(v),
        }
    }

    /// The value of an expression, or a chain that has not been asked for anything.
    fn lazy(&mut self, n: &'a Node) -> R<Val> {
        let v = self.evaluated(n)?;
        // A character counts as its number where that is called for.
        Ok(match (n.ty.get(), v) {
            (Some(Ty::I64), Val::Char(c)) => Val::Int(c),
            (_, v) => v,
        })
    }

    fn evaluated(&mut self, n: &'a Node) -> R<Val> {
        let v = match n.kind {
            Kind::Int if n.ty.get() == Some(Ty::F64) => Val::Float(whole_number(&n.val) as f64),
            Kind::Int if n.ty.get() == Some(Ty::Named("big", &[])) => {
                Val::Big(Val::Int(whole_number(&n.val)).whole())
            }
            Kind::Int => Val::Int(whole_number(&n.val)),
            Kind::Float => Val::Float(n.val.parse().expect("a number")),
            Kind::Char if n.ty.get() == Some(Ty::String) => Val::text(&n.val),
            Kind::Char => Val::Char(n.val.chars().next().map_or(0, |c| i64::from(u32::from(c)))),
            Kind::Loop => {
                self.label = "";
                loop {
                    self.tick()?;
                    let (slots, vars) = (self.slots.len(), self.vars.len());
                    match self.block(&n.kids[0]) {
                        Ok(_) => {}
                        Err(Stop::Continue(name)) if name.is_empty() || name == n.val => {}
                        Err(Stop::Break(name, v)) if name.is_empty() || name == n.val => break v,
                        Err(stop) => return Err(stop),
                    }
                    self.release(slots);
                    self.vars.truncate(vars);
                }
            }
            Kind::Bool => Val::Bool(n.val == "true"),
            Kind::Str => Val::text(&n.val),
            Kind::Var if self.variable(&n.val).is_none() && !n.val.contains('.') => {
                self.named(n, &n.val)?
            }
            Kind::Var | Kind::Ref | Kind::Index | Kind::Field => {
                let mark = self.slots.len();
                let place = self.place(n)?;
                let v = self.read(&place).clone();
                self.release(mark);
                v
            }
            Kind::StructLit => self.struct_value(n)?,
            Kind::ArrayLit => {
                let mut items = Vec::with_capacity(n.kids.len());
                for e in &n.kids {
                    items.push(self.eval(e)?);
                }
                Val::list(items)
            }
            Kind::ArrayRepeat => {
                let value = self.eval(&n.kids[0])?;
                let count = self.eval(&n.kids[1])?.int();
                if count < 0 {
                    return self.trap(&format!("a list cannot have {count} elements"), n);
                }
                if count as usize > MAX_PARTS {
                    return Err(Stop::Limit);
                }
                Val::list(vec![value; count as usize])
            }
            Kind::Unary if n.val == "*" => self.lazy(&n.kids[0])?,
            Kind::Unary => match (n.val.as_str(), self.eval(&n.kids[0])?) {
                ("-", Val::Int(v) | Val::Char(v)) => Val::Int(v.wrapping_neg()),
                ("-", Val::Float(v)) => Val::Float(-v),
                ("-", Val::Big(v)) => Val::Big(v.negated()),
                ("!", Val::Int(v)) => Val::Int(!v),
                (_, v) => Val::Bool(!v.truth()),
            },
            Kind::Call if is_opened(n) => {
                let place = self.place(n)?;
                self.read(&place).clone()
            }
            Kind::Call => {
                let mark = self.slots.len();
                let v = self.call_node(n)?;
                self.release(mark);
                v
            }
            Kind::Try => match self.eval(&n.kids[0])? {
                Val::Variant(name, _, holds) if matches!(&*name, "some" | "ok") => holds[0].clone(),
                other => return Err(Stop::Return(other)),
            },
            Kind::Binary => self.binary(n)?,
            Kind::Range if n.val == "a.." => chains::numbers_from(self.eval(&n.kids[0])?.int()),
            Kind::Range => {
                let (from, to) = (self.eval(&n.kids[0])?.int(), self.eval(&n.kids[1])?.int());
                let to = to.wrapping_add(i64::from(n.val.contains('=')));
                Val::Range(from, 1, to.wrapping_sub(from).max(0))
            }
            Kind::Lambda => {
                self.lambdas.push(Lambda {
                    node: n,
                    around: self.vars.clone(),
                    function: self.running.last().expect("a running function"),
                });
                Val::Fn(format!("|{}", self.lambdas.len() - 1))
            }
            Kind::If => {
                if self.eval(&n.kids[0])?.truth() {
                    return self.block(&n.kids[1]);
                }
                match n.kids.get(2) {
                    Some(e) if e.kind == Kind::If => return self.lazy(e),
                    Some(e) => return self.block(e),
                    None => Val::Unit,
                }
            }
            Kind::Match => {
                let (slots, vars) = (self.slots.len(), self.vars.len());
                let v = self.match_(n)?;
                self.release_after(slots, &v);
                self.vars.truncate(vars);
                v
            }
            other => panic!("interpreter: unexpected expression {}", other.name()),
        };
        Ok(v)
    }

    /// What a name that is no variable stands for.
    fn named(&mut self, n: &'a Node, name: &str) -> R<Val> {
        let full = match n.target.get() {
            Some(Ty::Named(full, _)) => full.to_string(),
            _ => name.to_string(),
        };
        if let Some(c) = self.consts.get(full.as_str()).copied() {
            let outer = std::mem::take(&mut self.vars);
            let v = self.eval(&c.kids[1]);
            self.vars = outer;
            return v;
        }
        if let Some(v) = self.variant(&full, &[]) {
            return Ok(v);
        }
        if let Some(v) = library::constant(&full) {
            return Ok(v);
        }
        if self.fns.contains_key(full.as_str()) {
            return Ok(Val::Fn(full));
        }
        panic!("interpreter: unresolved name `{full}`")
    }

    fn struct_value(&mut self, n: &'a Node) -> R<Val> {
        let mut given = Vec::with_capacity(n.kids.len());
        for init in &n.kids {
            let v = self.eval(&init.kids[0])?;
            given.push((init.val.clone(), v));
        }
        let full = match n.target.get().or(n.ty.get()) {
            Some(Ty::Named(full, _)) => full.to_string(),
            _ => n.val.clone(),
        };
        if full.starts_with('(') {
            return Ok(Val::Struct(Rc::from(full), Rc::new(given)));
        }
        if let Some((owner, name)) = full.rsplit_once("::") {
            if let Some(item) = self.enums.get(owner) {
                let at = members(item).iter().position(|v| v.val == name);
                let names = self.names_inside(owner, at.expect("a variant"));
                let args: Vec<Arg> = names
                    .iter()
                    .map(|name| {
                        let found = given.iter().find(|(n, _)| n == name);
                        Arg::Val(found.expect("every value is there").1.clone())
                    })
                    .collect();
                return Ok(self.variant(&full, &args).expect("a variant"));
            }
        }
        let fields = members(self.structs[full.as_str()])
            .iter()
            .map(|f| {
                let found = given.iter().find(|(name, _)| *name == f.val);
                found.cloned().expect("every field has a value")
            })
            .collect();
        Ok(Val::Struct(Rc::from(last_part(&full)), Rc::new(fields)))
    }

    fn match_(&mut self, n: &'a Node) -> R<Val> {
        let mut subject = self.place(&n.kids[0])?;
        if !n.kids[1..].iter().flat_map(|arm| &arm.kids).any(lends) {
            subject = self.new_place(self.read(&subject).clone());
        }
        for arm in &n.kids[1..] {
            let body = arm.kids.last().expect("an arm has a body");
            for p in graft::ast::patterns(arm) {
                let vars = self.vars.len();
                if self.fits(&subject, p)? {
                    let holds = match graft::ast::guard(arm) {
                        Some(guard) => self.eval(&guard.kids[0])?.truth(),
                        None => true,
                    };
                    if holds {
                        return self.block(body);
                    }
                }
                self.vars.truncate(vars);
            }
        }
        panic!("interpreter: no arm fits {:?}", self.read(&subject))
    }

    /// Whether a value fits a pattern, whose variables are declared if so.
    fn fits(&mut self, subject: &Place, p: &'a Node) -> R<bool> {
        match p.kind {
            Kind::Pattern | Kind::Bind if p.val == "_" => return Ok(true),
            Kind::Bind => {
                self.bind(&p.val, subject.clone(), p)?;
                return Ok(true);
            }
            Kind::OneOf => {
                for one in &p.kids {
                    if self.fits(subject, one)? {
                        return Ok(true);
                    }
                }
                return Ok(false);
            }
            Kind::Pattern if p.val == graft::ast::NAMED => {
                self.bind(&p.kids[0].val, subject.clone(), &p.kids[0])?;
                return self.fits(subject, &p.kids[1]);
            }
            Kind::Pattern if p.val.starts_with('(') && !p.kids.is_empty() => {
                let Val::Struct(_, parts) = self.read(subject) else {
                    panic!(
                        "interpreter: a tuple as the pattern of {:?}",
                        self.read(subject)
                    )
                };
                let names = vec![""; parts.len()];
                for (i, k) in graft::ast::inner_patterns(p, &names) {
                    if !self.fits(&subject.then(Step::Field(i.to_string())), k)? {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
            Kind::Pattern => {}
            Kind::RangePattern => {
                let (from, to) = (self.eval(&p.kids[0])?.int(), self.eval(&p.kids[1])?.int());
                return Ok((from..=to).contains(&self.read(subject).int()));
            }
            _ => {
                let v = self.eval(p)?;
                return Ok(self.read(subject).same(&v));
            }
        }
        let Some(Ty::Named(full, _)) = p.target.get() else {
            self.bind(&p.val, subject.clone(), p)?;
            return Ok(true);
        };
        if let Some(c) = self.consts.get(full).copied() {
            let v = self.eval(&c.kids[1])?;
            return Ok(self.read(subject).same(&v));
        }
        // The fields of a struct.
        if let Val::Struct(..) = self.read(subject) {
            for f in p.kids.iter().filter(|f| !f.kids.is_empty()) {
                if !self.fits(&subject.then(Step::Field(f.val.clone())), &f.kids[0])? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        let Val::Variant(name, _, holds) = self.read(subject) else {
            panic!(
                "interpreter: a variant as the pattern of {:?}",
                self.read(subject)
            )
        };
        let (name, fields) = name.split_once('{').unwrap_or((name, ""));
        if name != last_part(full) {
            return Ok(false);
        }
        let names: Vec<&str> = match fields.is_empty() {
            true => vec![""; holds.len()],
            false => fields.trim_end_matches('}').split(',').collect(),
        };
        for (i, k) in graft::ast::inner_patterns(p, &names) {
            if !self.fits(&subject.then(Step::Item(i)), k)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn binary(&mut self, n: &'a Node) -> R<Val> {
        let left = self.eval(&n.kids[0])?;
        match n.val.as_str() {
            "&&" if !left.truth() => return Ok(left),
            "||" if left.truth() => return Ok(left),
            "&&" | "||" => return self.eval(&n.kids[1]),
            _ => {}
        }
        let right = self.eval(&n.kids[1])?;
        self.operation(&n.val, left, right, n)
    }

    fn operation(&self, op: &str, left: Val, right: Val, n: &Node) -> R<Val> {
        use std::cmp::Ordering::{Equal, Greater, Less};
        let (left, right) = match (&left, &right) {
            (Val::Big(_), Val::Int(_)) => (left, Val::Big(right.whole())),
            (Val::Int(_), Val::Big(_)) => (Val::Big(left.whole()), right),
            (Val::Str(_), Val::Char(_)) => {
                let mut text = Vec::new();
                right.show(&mut text, false);
                (left, Val::bytes(text))
            }
            (Val::Char(a), Val::Int(b) | Val::Char(b)) => (Val::Int(*a), Val::Int(*b)),
            (Val::Int(a), Val::Char(b)) => (Val::Int(*a), Val::Int(*b)),
            _ => (left, right),
        };
        let order = |fits: &[std::cmp::Ordering]| {
            let found = left.order(&right);
            Ok(Val::Bool(found.is_some_and(|o| fits.contains(&o))))
        };
        match op {
            "==" => return Ok(Val::Bool(left.same(&right))),
            "!=" => return Ok(Val::Bool(!left.same(&right))),
            "<" => return order(&[Less]),
            "<=" => return order(&[Less, Equal]),
            ">" => return order(&[Greater]),
            ">=" => return order(&[Greater, Equal]),
            _ => {}
        }
        Ok(match (left, right) {
            (Val::Int(l), Val::Int(r)) => Val::Int(match op {
                "+" => l.wrapping_add(r),
                "-" => l.wrapping_sub(r),
                "*" => l.wrapping_mul(r),
                "/" | "%" if r == 0 => return self.trap("division by zero", n),
                "/" => l.wrapping_div(r),
                "%" => l.wrapping_rem(r),
                "&" => l & r,
                "|" => l | r,
                "^" => l ^ r,
                "<<" => l.wrapping_shl((r & 63) as u32),
                ">>" => l.wrapping_shr((r & 63) as u32),
                other => panic!("interpreter: unknown operator {other}"),
            }),
            (Val::Big(l), Val::Big(r)) => Val::Big(match op {
                "+" => l.add(&r),
                "-" => l.add(&r.negated()),
                "*" => l.mul(&r),
                "/" | "%" if r.is_zero() => return self.trap("division by zero", n),
                "/" => l.divide(&r).0,
                "%" => l.divide(&r).1,
                other => panic!("interpreter: unknown operator {other}"),
            }),
            (Val::Float(l), Val::Float(r)) => Val::Float(match op {
                "+" => l + r,
                "-" => l - r,
                "*" => l * r,
                "/" => l / r,
                other => panic!("interpreter: unknown operator {other}"),
            }),
            (Val::Str(mut l), Val::Str(r)) if op == "+" => {
                self.not_too_large(&Val::Str(l.clone()))?;
                Rc::make_mut(&mut l).extend_from_slice(&r);
                Val::Str(l)
            }
            (Val::Bool(l), Val::Bool(r)) => Val::Bool(match op {
                "&" => l & r,
                "|" => l | r,
                "^" => l ^ r,
                other => panic!("interpreter: unknown operator {other}"),
            }),
            (l, r) => panic!("interpreter: {l:?} {op} {r:?}"),
        })
    }
}

/// Whether a value is a chain or has one directly inside.
fn holds_chain(v: &Val) -> bool {
    match v {
        Val::Chain(_) => true,
        Val::Variant(_, _, holds) => holds.iter().any(holds_chain),
        Val::Struct(_, fields) => fields.iter().any(|(_, v)| holds_chain(v)),
        _ => false,
    }
}

/// Whether a call opens a `RefCell`, whose value is in the place of the cell here.
fn is_opened(n: &Node) -> bool {
    let opens = ["std::refcell::borrow", "std::refcell::borrow_mut"];
    matches!(n.target.get(), Some(Ty::Named(full, _)) if opens.contains(&full))
}

/// The parts of a list of names between commas that stand in no parentheses.
fn pieces(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut open = 0;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' => open += 1,
            ')' | ']' => open -= 1,
            ',' if open == 0 => {
                parts.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(text[start..].trim());
    parts
}

/// Whether a loop or a pattern binds something that can be changed in its place. What
/// anything else binds is the value from before the first round or the arm.
fn lends(n: &Node) -> bool {
    matches!(n.ty.get(), Some(Ty::Ref(_, true)))
        || matches!(n.kind, Kind::Pattern | Kind::FieldInit | Kind::OneOf)
            && n.kids.iter().any(lends)
}
