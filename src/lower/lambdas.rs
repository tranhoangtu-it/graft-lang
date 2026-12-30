//! Lambdas: functions inside of a function. The value of one is the address of a block that
//! starts with the address of its code; what it uses from around it follows, a word or an
//! address each. While it runs, all of that stays as it was when the block was written.

use std::collections::HashSet;

use super::exprs::Spot;
use super::flow::{changed_in_place, Flow, Loop, Var};
use super::values::Place;
use super::{internal, Lowerer, R};
use crate::ast::Node;
use crate::check;
use crate::ir::{Door, Expr, Func, Local, Stmt};
use crate::layout::makeup;
use crate::names;
use crate::types::Ty;

/// What a lambda knows about the function around it.
pub(super) struct Around<'a> {
    /// Holds the address of the block.
    env: Local,
    /// The words of the block after the first one, as the function around it has them.
    given: Vec<Expr>,
    /// The variables in it.
    seen: Vec<Var<'a>>,
    /// What runs first: the words are read once.
    start: Vec<Stmt>,
    /// Which words belong to which variable: its name, its type, whether it is reached by its
    /// address, and the places of its words among those given.
    used: Vec<Used<'a>>,
    /// How many words of the block come before these.
    pub(super) before: usize,
}

pub(super) struct Used<'a> {
    name: &'a str,
    ty: Ty,
    by_address: bool,
    words: std::ops::Range<usize>,
}

impl Around<'_> {
    /// Puts what was given into the order of the names of the variables, so that it does not
    /// depend on what the lambda does first, and says in a text what there is.
    fn in_order(&mut self) -> String {
        self.used.sort_by_key(|u| u.name);
        let mut key = String::new();
        let mut order: Vec<usize> = Vec::with_capacity(self.given.len());
        for u in &self.used {
            let how = if u.by_address { "at" } else { "of" };
            key.push_str(&format!("{} {how} {};", u.name, u.words.len()));
            order.extend(u.words.clone());
        }
        let given = std::mem::take(&mut self.given);
        self.given = order.iter().map(|i| given[*i].clone()).collect();
        let mut at = 0;
        for u in &mut self.used {
            let count = u.words.len();
            u.words = at..at + count;
            at += count;
        }
        // The words are read in the order in which they were given.
        let before = self.before as i32;
        for (i, s) in self.start.iter_mut().enumerate() {
            if let (Stmt::Set(_, read), Some(at)) = (s, order.iter().position(|o| *o == i)) {
                *read = Expr::Get(self.env).load(8 * (before + at as i32));
            }
        }
        key
    }
}

/// What belongs to one function while it is lowered, put aside for a lambda in it.
pub(super) struct Body<'a> {
    symbol: String,
    vars: Vec<Var<'a>>,
    base: usize,
    flow: Flow,
    loops: Vec<Loop<'a>>,
    in_memory: HashSet<&'a str>,
    locals: Vec<usize>,
    frozen: Vec<bool>,
    framed: HashSet<Local>,
    out: Vec<Stmt>,
    ret: Ty,
    ret_at: Option<Local>,
    place: Option<(Local, Local)>,
    inner: Vec<Func>,
    around: Option<Around<'a>>,
    doors: Vec<Door>,
    frames: Vec<usize>,
}

impl<'a> Body<'a> {
    fn new(symbol: String, ret: Ty) -> Body<'a> {
        Body {
            symbol,
            vars: Vec::new(),
            base: 0,
            flow: Flow::default(),
            loops: Vec::new(),
            in_memory: HashSet::new(),
            locals: Vec::new(),
            frozen: Vec::new(),
            framed: HashSet::new(),
            out: Vec::new(),
            ret,
            ret_at: None,
            place: None,
            inner: Vec::new(),
            around: None,
            doors: Vec::new(),
            frames: Vec::new(),
        }
    }
}

impl<'a> Lowerer<'a> {
    /// Goes on with another function, and puts the current one where that was.
    fn swap(&mut self, other: &mut Body<'a>) {
        use std::mem::swap;
        swap(&mut self.symbol, &mut other.symbol);
        swap(&mut self.vars, &mut other.vars);
        swap(&mut self.base, &mut other.base);
        swap(&mut self.flow, &mut other.flow);
        swap(&mut self.loops, &mut other.loops);
        swap(&mut self.in_memory, &mut other.in_memory);
        swap(&mut self.locals, &mut other.locals);
        swap(&mut self.frozen, &mut other.frozen);
        swap(&mut self.framed, &mut other.framed);
        swap(&mut self.out, &mut other.out);
        swap(&mut self.ret, &mut other.ret);
        swap(&mut self.ret_at, &mut other.ret_at);
        swap(&mut self.place, &mut other.place);
        swap(&mut self.inner, &mut other.inner);
        swap(&mut self.around, &mut other.around);
        swap(&mut self.doors, &mut other.doors);
        swap(&mut self.frames, &mut other.frames);
    }

    /// Lowers a function that stands inside of the current one.
    pub(super) fn inner_function<X>(
        &mut self,
        symbol: String,
        ret: Ty,
        lower: impl FnOnce(&mut Self) -> R<X>,
    ) -> R<X> {
        let mut other = Body::new(symbol, ret);
        self.swap(&mut other);
        self.outer.push(other);
        let made = lower(self);
        let Some(mut outer) = self.outer.pop() else {
            return internal("a lambda in no function");
        };
        self.swap(&mut outer);
        made
    }

    /// The value of `|a, b| value`.
    pub(super) fn lambda(&mut self, n: &'a Node) -> R<Expr> {
        let ty = self.ty(n)?;
        if let Some(function) = ty.called_once() {
            return self.lambda_once(n, function);
        }
        let Ty::Fn(params, ret) = ty else {
            return internal("a lambda that is no function");
        };
        let number = self.inner.len();
        // No function can have this name, so no call in it is taken for one of itself.
        let symbol = format!("{} lambda {number}", self.symbol);
        let (func, given, used) =
            self.inner_function(symbol, *ret, |s| s.lambda_body(n, params, None))?;
        self.inner.push(func);
        if given.is_empty() {
            return Ok(Expr::InnerValue(number));
        }
        if check::is_kept(n) {
            return self.kept_block(number, given, &used);
        }
        let block = self.local(1 + given.len(), true);
        let mut words = vec![Expr::InnerCode(number)];
        words.extend(given);
        self.write(Place::at(Expr::Addr(block, 0)), words)?;
        Ok(Expr::Addr(block, 0))
    }

    /// The block of a lambda that goes on after the function around it. It lies on the heap with
    /// copies of all it uses, and stays there: whoever has the lambda is not counted.
    fn kept_block(&mut self, number: usize, given: Vec<Expr>, used: &[Used<'a>]) -> R<Expr> {
        let mut words = given;
        self.hold_all(&mut words);
        for u in used {
            let place = match u.by_address {
                true => Place::at(words[u.words.start].clone()),
                false => Place::Words(words[u.words.clone()].to_vec()),
            };
            let mut copy = match self.layouts.is_owned(u.ty) {
                true => self.clone_of(u.ty, place)?,
                false => self.read(place, u.ty)?,
            };
            self.hold_all(&mut copy);
            if u.by_address {
                let bytes = Expr::Const(8 * copy.len().max(1) as i64);
                let cell = self.runtime("__alloc", vec![bytes]);
                let cell = self.steady(cell);
                self.write(Place::at(cell.clone()), copy)?;
                copy = vec![cell];
            }
            words.splice(u.words.clone(), copy);
        }
        words.insert(0, Expr::InnerCode(number));
        let bytes = Expr::Const(8 * words.len() as i64);
        let block = self.runtime("__alloc", vec![bytes]);
        let block = self.steady(block);
        self.write(Place::at(block.clone()), words)?;
        Ok(block)
    }

    /// The function a lambda is, and the words it needs from around it. What it takes along
    /// lies in its block before those.
    pub(super) fn lambda_body(
        &mut self,
        n: &'a Node,
        types: &[Ty],
        along: Option<&[(&'a str, Ty)]>,
    ) -> R<(Func, Vec<Expr>, Vec<Used<'a>>)> {
        let Some((body, binds)) = n.kids.split_last() else {
            return internal("a lambda without a body");
        };
        changed_in_place(body, &mut self.in_memory);
        self.names_line = self.line(n);
        let env = self.word_local();
        self.around = Some(Around {
            env,
            given: Vec::new(),
            seen: Vec::new(),
            start: Vec::new(),
            used: Vec::new(),
            before: 1,
        });
        if let Some(along) = along {
            let before = self.unpack(env, along)?;
            if let Some(around) = &mut self.around {
                around.before = before;
            }
        }
        let mut params = Vec::new();
        let mut parts = Vec::new();
        for (b, ty) in binds.iter().zip(types) {
            if names::parts(&b.val).is_none() {
                let (name, _) = names::variable(&b.val);
                self.parameter(name, *ty, &mut params)?;
                continue;
            }
            // The parts are taken out when all parameters have their place.
            let words = match ty {
                Ty::Ref(..) => 1,
                _ => self.layouts.width(*ty)?,
            };
            let words = self.word_locals(words);
            params.extend_from_slice(&words);
            let words: Vec<Expr> = words.into_iter().map(Expr::Get).collect();
            parts.push((b.val.as_str(), *ty, words));
        }
        if self.layouts.width(self.ret)? > 1 {
            let at = self.word_local();
            params.push(at);
            self.ret_at = Some(at);
        }
        for (names, ty, mut words) in parts {
            if let Ty::Ref(inner, _) = ty {
                let place = self.lent(words.remove(0), *inner)?;
                self.declare_seen(names, ty, place, Self::name_place)?;
            } else {
                self.declare_given(names, ty, words)?;
            }
        }
        if self.ret == Ty::Unit {
            self.block(body)?;
        } else {
            let mut values = self.block_value(body, self.ret)?;
            if !self.flow.stopped {
                self.after(&mut values, |s| s.free_down_to(0))?;
                self.give(values)?;
                self.flow.stopped = true;
            }
        }
        self.leave(0)?;
        let Some(mut around) = self.around.take() else {
            return internal("a lambda with nothing around it");
        };
        let mut key = String::new();
        // What a thread took along is in no key, so its block stays with the code it has.
        if self.is_hot && along.is_none() {
            key = around.in_order();
            let used = around.used.iter().map(|u| u.ty);
            let handed = types.iter().copied().chain([self.ret]);
            key.push_str(&makeup(used.chain(handed).collect(), self.types));
        }
        let mut stmts = around.start;
        stmts.append(&mut self.out);
        let func = Func {
            symbol: std::mem::take(&mut self.symbol),
            title: self.title.clone(),
            params,
            locals: std::mem::take(&mut self.locals),
            body: stmts,
            place: None,
            needs: Vec::new(),
            inner: std::mem::take(&mut self.inner),
            env: Some(env),
            knows_threads: false,
            doors: Vec::new(),
            key,
        };
        Ok((func, around.given, around.used))
    }

    /// A variable of the function around the lambda.
    pub(super) fn variable_around(&mut self, name: &str) -> R<Option<Spot>> {
        let Some(around) = &self.around else {
            return Ok(None);
        };
        if let Some(v) = around.seen.iter().find(|v| v.name == name) {
            return Ok(Some(Spot {
                place: v.place.clone(),
                ty: v.ty,
                owner: None,
                held: false,
            }));
        }
        let Some(mut outer) = self.outer.pop() else {
            return Ok(None);
        };
        self.swap(&mut outer);
        let found = self.variable(name);
        let known = self.find(name).map(|v| self.vars[v].name);
        let further = self.around.as_ref().and_then(|a| {
            let seen = a.seen.iter().find(|v| v.name == name);
            seen.map(|v| v.name)
        });
        self.swap(&mut outer);
        self.outer.push(outer);
        let (Some(spot), Some(name)) = (found?, known.or(further)) else {
            return Ok(None);
        };
        let count = |s: &Self| s.around.as_ref().map_or(0, |a| a.given.len());
        let (first, by_address) = (count(self), matches!(spot.place, Place::Memory { .. }));
        let place = match spot.place {
            Place::Words(words) => Place::Words(
                words
                    .into_iter()
                    .map(|w| self.given(w))
                    .collect::<R<Vec<Expr>>>()?,
            ),
            place => Place::at(self.given(place.address()?)?),
        };
        let words = first..count(self);
        if let Some(around) = &mut self.around {
            around.used.push(Used {
                name,
                ty: spot.ty,
                by_address,
                words,
            });
            around.seen.push(Var::plain(name, spot.ty, place.clone()));
        }
        Ok(Some(Spot {
            place,
            ty: spot.ty,
            owner: None,
            held: false,
        }))
    }

    /// A word of the function around the lambda, inside of the lambda.
    fn given(&mut self, word: Expr) -> R<Expr> {
        if matches!(
            word,
            Expr::Const(_) | Expr::Text(_) | Expr::Data(_) | Expr::Table(_)
        ) {
            return Ok(word);
        }
        let local = self.word_local();
        let Some(around) = &mut self.around else {
            return internal("a word from around no lambda");
        };
        let at = 8 * (around.before + around.given.len()) as i32;
        around.given.push(word);
        let read = Expr::Get(around.env).load(at);
        around.start.push(Stmt::Set(local, read));
        Ok(Expr::Get(local))
    }
}
