//! Reference interpreter: runs the tree directly with the documented semantics
//! (wrapping i64 arithmetic, division by zero and out-of-range indexing trap with
//! exit code 101, left-to-right evaluation, short-circuit `&&` / `||`). Compiled
//! code is tested against it as an independent oracle.
//!
//! Arrays are shared cells: a borrow (`&a`, `&mut a`) hands the callee the same
//! cell, which is exactly what passing the address of the caller's array does.
//!
//! A `string` is owned the same way, and `&s` hands a callee a read-only view
//! of its bytes. A `vec` has one owner at a time. Reading the variable that holds it moves it
//! out (the variable becomes `Moved`), and whatever a scope still holds when it
//! ends is dropped, which is counted. The compiler gets its drops from a rewrite
//! of the tree; counting them here, from the scopes alone, is what makes
//! `heap_live()` an independent check on that rewrite.
#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use graft::ast::{Kind, Node};

use super::Ran;

enum Stop {
    /// A runtime error, with the message the program reports.
    Trap(String),
    Limit,
}

type R<T> = Result<T, Stop>;

enum Flow {
    Next,
    Return(Val),
}

#[derive(Clone)]
enum Val {
    Int(i64),
    Text(Rc<str>),
    Arr(Rc<RefCell<Vec<i64>>>),
    /// An owned vec: the only handle that is counted and dropped.
    Vec(Rc<RefCell<Vec<i64>>>),
    /// An owned string, counted and dropped like a vec.
    Str(Rc<RefCell<Vec<u8>>>),
    /// `&s`: a view of a string's bytes.
    Bytes(Rc<RefCell<Vec<u8>>>),
    /// What a variable holds after its vec moved away.
    Moved,
    /// A struct is a plain value: reading it copies the fields.
    Struct(Vec<(String, Val)>),
}

impl Val {
    fn int(&self) -> i64 {
        match self {
            Val::Int(v) => *v,
            _ => panic!("interpreter: expected an integer"),
        }
    }
}

struct Frame {
    scopes: Vec<Vec<(String, Val)>>,
}

impl Frame {
    fn find(&mut self, name: &str) -> &mut Val {
        for scope in self.scopes.iter_mut().rev() {
            if let Some((_, v)) = scope.iter_mut().rev().find(|(n, _)| n == name) {
                return v;
            }
        }
        panic!("interpreter: unresolved variable `{name}`");
    }

    /// Reads a name or a field path such as `p.a.x`.
    fn read(&mut self, path: &str) -> Val {
        let mut parts = path.split('.');
        let mut current = self.find(parts.next().expect("name")).clone();
        for field in parts {
            let Val::Struct(fields) = current else {
                panic!("interpreter: `{path}` reads a field of a non-struct")
            };
            current = fields
                .into_iter()
                .find(|(n, _)| n == field)
                .map(|(_, v)| v)
                .unwrap_or_else(|| panic!("interpreter: no field `{field}`"));
        }
        current
    }

    fn write(&mut self, path: &str, value: Val) {
        let mut parts = path.split('.');
        let mut slot = self.find(parts.next().expect("name"));
        for field in parts {
            let Val::Struct(fields) = slot else {
                panic!("interpreter: `{path}` writes a field of a non-struct")
            };
            slot = &mut fields
                .iter_mut()
                .find(|(n, _)| n == field)
                .unwrap_or_else(|| panic!("interpreter: no field `{field}`"))
                .1;
        }
        *slot = value;
    }
}

const STEP_LIMIT: u64 = 3_000_000;
const MAX_CALL_DEPTH: usize = 200;

struct Machine<'a> {
    fns: HashMap<&'a str, &'a Node>,
    out: Vec<u8>,
    steps: u64,
    /// Vecs created and not yet dropped.
    live: i64,
    /// Names of the functions being run, the current one last.
    running: Vec<&'a str>,
}

/// Returns (stdout, exit code), or `None` when the program runs past the step limit.
pub fn interpret(items: &[Node]) -> Option<(String, i32)> {
    interpret_full(items).map(|ran| (ran.out, ran.code))
}

/// Like `interpret`, with what the program reports as errors. The lines are the
/// ones the parser noted, in a file called `test.gft`.
pub fn interpret_full(items: &[Node]) -> Option<Ran> {
    let fns = items.iter().map(|f| (f.val.as_str(), f)).collect();
    let mut m = Machine {
        fns,
        out: Vec::new(),
        steps: 0,
        live: 0,
        running: Vec::new(),
    };
    match m.call("main", &[], 0, None) {
        Ok(_) => Some(Ran {
            out: lossy(&m.out),
            err: String::new(),
            code: 0,
        }),
        Err(Stop::Trap(err)) => Some(Ran {
            out: lossy(&m.out),
            err,
            code: 101,
        }),
        Err(Stop::Limit) => None,
    }
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The bytes behind text, a string or a view of one.
fn bytes_of(v: &Val) -> Vec<u8> {
    match v {
        Val::Text(t) => t.as_bytes().to_vec(),
        Val::Str(b) | Val::Bytes(b) => b.borrow().clone(),
        _ => panic!("interpreter: expected text or a string"),
    }
}

impl<'a> Machine<'a> {
    /// A runtime error at the line of `n`.
    fn trap<T>(&self, reason: String, n: &Node) -> R<T> {
        let function = self.running.last().expect("a running function");
        Err(Stop::Trap(format!(
            "error: {reason}\n  at test.gft:{} in {function}\n",
            n.line.get()
        )))
    }

    /// An index that is negative or past the end traps, like the compiled
    /// unsigned comparison against the length.
    fn in_range(&self, index: i64, len: usize, n: &Node) -> R<usize> {
        match usize::try_from(index).ok().filter(|&i| i < len) {
            Some(i) => Ok(i),
            None => self.trap(format!("index {index} is out of range for length {len}"), n),
        }
    }

    fn tick(&mut self) -> R<()> {
        self.steps += 1;
        if self.steps > STEP_LIMIT {
            Err(Stop::Limit)
        } else {
            Ok(())
        }
    }

    /// `at` is the call itself; the start of the program has none.
    fn call(&mut self, name: &str, args: &[Val], depth: usize, at: Option<&Node>) -> R<Val> {
        self.tick()?;
        match name {
            "print" => {
                self.out
                    .extend_from_slice(format!("{}\n", args[0].int()).as_bytes());
                return Ok(Val::Int(0));
            }
            "print_text" => {
                self.out.extend_from_slice(&bytes_of(&args[0]));
                return Ok(Val::Int(0));
            }
            "len" => {
                let n = match &args[0] {
                    Val::Arr(a) | Val::Vec(a) => a.borrow().len(),
                    other => bytes_of(other).len(),
                };
                return Ok(Val::Int(n as i64));
            }
            "string_new" => {
                self.live += 1;
                return Ok(Val::Str(Rc::new(RefCell::new(Vec::new()))));
            }
            "string_from" => {
                self.live += 1;
                return Ok(Val::Str(Rc::new(RefCell::new(bytes_of(&args[0])))));
            }
            "string_push" => {
                let Val::Str(bytes) = &args[0] else {
                    panic!("interpreter: string_push needs a string")
                };
                bytes.borrow_mut().push(args[1].int() as u8);
                return Ok(args[0].clone());
            }
            "string_append" => {
                let Val::Str(bytes) = &args[0] else {
                    panic!("interpreter: string_append needs a string")
                };
                let more = bytes_of(&args[1]);
                bytes.borrow_mut().extend_from_slice(&more);
                return Ok(args[0].clone());
            }
            "vec_new" => {
                self.live += 1;
                return Ok(Val::Vec(Rc::new(RefCell::new(Vec::new()))));
            }
            "vec_push" => {
                let Val::Vec(cells) = &args[0] else {
                    panic!("interpreter: vec_push needs a vec")
                };
                cells.borrow_mut().push(args[1].int());
                return Ok(args[0].clone());
            }
            "heap_live" => return Ok(Val::Int(self.live)),
            "byte_at" => {
                let bytes = bytes_of(&args[0]);
                let at = at.expect("a call");
                let i = self.in_range(args[1].int(), bytes.len(), at)?;
                return Ok(Val::Int(i64::from(bytes[i])));
            }
            _ => {}
        }
        if depth >= MAX_CALL_DEPTH {
            return Err(Stop::Limit);
        }
        let f = self.fns[name];
        let params = f.kids[0]
            .kids
            .iter()
            .zip(args)
            .map(|(p, a)| (p.val.clone(), a.clone()))
            .collect();
        let mut frame = Frame {
            scopes: vec![params],
        };
        self.running.push(&f.val);
        let flow = self.block(&f.kids[3], &mut frame, depth)?;
        self.running.pop();
        self.leave_scope(&mut frame);
        match flow {
            Flow::Return(v) => Ok(v),
            Flow::Next => Ok(Val::Int(0)),
        }
    }

    /// Closes the innermost scope, dropping the vecs it still owns.
    fn leave_scope(&mut self, frame: &mut Frame) {
        let scope = frame.scopes.pop().unwrap_or_default();
        self.live -= scope
            .iter()
            .filter(|(_, v)| matches!(v, Val::Vec(_) | Val::Str(_)))
            .count() as i64;
    }

    fn block(&mut self, b: &Node, frame: &mut Frame, depth: usize) -> R<Flow> {
        frame.scopes.push(Vec::new());
        for s in &b.kids {
            if let Flow::Return(v) = self.stmt(s, frame, depth)? {
                self.leave_scope(frame);
                return Ok(Flow::Return(v));
            }
        }
        self.leave_scope(frame);
        Ok(Flow::Next)
    }

    fn stmt(&mut self, s: &Node, frame: &mut Frame, depth: usize) -> R<Flow> {
        self.tick()?;
        match s.kind {
            Kind::Let | Kind::LetMut => {
                let v = self.eval(&s.kids[1], frame, depth)?;
                frame
                    .scopes
                    .last_mut()
                    .expect("scope")
                    .push((s.val.clone(), v));
            }
            Kind::Assign => {
                let v = self.eval(&s.kids[0], frame, depth)?;
                frame.write(&s.val, v);
            }
            Kind::AssignIndex => {
                let value = self.eval(&s.kids[1], frame, depth)?.int();
                let index = self.eval(&s.kids[0], frame, depth)?.int();
                let (Val::Arr(cells) | Val::Vec(cells)) = frame.find(&s.val).clone() else {
                    panic!("interpreter: `{}` is not an array", s.val)
                };
                let mut cells = cells.borrow_mut();
                let at = self.in_range(index, cells.len(), s)?;
                cells[at] = value;
            }
            Kind::If => {
                if self.eval(&s.kids[0], frame, depth)?.int() != 0 {
                    return self.block(&s.kids[1], frame, depth);
                }
                if let Some(e) = s.kids.get(2) {
                    return if e.kind == Kind::If {
                        self.stmt(e, frame, depth)
                    } else {
                        self.block(e, frame, depth)
                    };
                }
            }
            Kind::While => {
                while self.eval(&s.kids[0], frame, depth)?.int() != 0 {
                    self.tick()?;
                    if let Flow::Return(v) = self.block(&s.kids[1], frame, depth)? {
                        return Ok(Flow::Return(v));
                    }
                }
            }
            Kind::Return => {
                let v = match s.kids.first() {
                    Some(e) => self.eval(e, frame, depth)?,
                    None => Val::Int(0),
                };
                return Ok(Flow::Return(v));
            }
            Kind::ExprStmt => {
                self.eval(&s.kids[0], frame, depth)?;
            }
            other => panic!("interpreter: unexpected statement {}", other.name()),
        }
        Ok(Flow::Next)
    }

    fn eval(&mut self, n: &Node, frame: &mut Frame, depth: usize) -> R<Val> {
        match n.kind {
            Kind::Int => Ok(Val::Int(n.val.parse::<u64>().expect("literal") as i64)),
            Kind::Bool => Ok(Val::Int(i64::from(n.val == "true"))),
            Kind::Str => Ok(Val::Text(Rc::from(n.val.as_str()))),
            Kind::Var => {
                let v = frame.read(&n.val);
                if matches!(v, Val::Vec(_) | Val::Str(_)) {
                    *frame.find(&n.val) = Val::Moved;
                }
                Ok(v)
            }
            Kind::StructLit => {
                let mut fields = Vec::with_capacity(n.kids.len());
                for init in &n.kids {
                    let v = self.eval(&init.kids[0], frame, depth)?;
                    fields.push((init.val.clone(), v));
                }
                Ok(Val::Struct(fields))
            }
            Kind::Ref => Ok(match frame.find(&n.kids[0].val).clone() {
                Val::Vec(cells) => Val::Arr(cells),
                Val::Str(bytes) => Val::Bytes(bytes),
                other => other,
            }),
            Kind::Index => {
                let index = self.eval(&n.kids[0], frame, depth)?.int();
                let (Val::Arr(cells) | Val::Vec(cells)) = frame.find(&n.val).clone() else {
                    panic!("interpreter: `{}` is not an array", n.val)
                };
                let cells = cells.borrow();
                let at = self.in_range(index, cells.len(), n)?;
                Ok(Val::Int(cells[at]))
            }
            Kind::ArrayLit => {
                let mut cells = Vec::with_capacity(n.kids.len());
                for e in &n.kids {
                    cells.push(self.eval(e, frame, depth)?.int());
                }
                Ok(Val::Arr(Rc::new(RefCell::new(cells))))
            }
            Kind::ArrayRepeat => {
                let value = self.eval(&n.kids[0], frame, depth)?.int();
                let len: usize = n.kids[1].val.parse().expect("array length");
                Ok(Val::Arr(Rc::new(RefCell::new(vec![value; len]))))
            }
            Kind::Unary => {
                let v = self.eval(&n.kids[0], frame, depth)?.int();
                Ok(Val::Int(if n.val == "-" {
                    v.wrapping_neg()
                } else {
                    v ^ 1
                }))
            }
            Kind::Call => {
                let mut args = Vec::with_capacity(n.kids.len());
                for (i, a) in n.kids.iter().enumerate() {
                    if graft::builtins::only_looks(&n.val, i) && a.kind == Kind::Var {
                        args.push(frame.read(&a.val));
                    } else {
                        args.push(self.eval(a, frame, depth)?);
                    }
                }
                self.call(&n.val, &args, depth + 1, Some(n))
            }
            Kind::Binary => self.binary(n, frame, depth).map(Val::Int),
            other => panic!("interpreter: unexpected expression {}", other.name()),
        }
    }

    fn binary(&mut self, n: &Node, frame: &mut Frame, depth: usize) -> R<i64> {
        let op = n.val.as_str();
        let l = self.eval(&n.kids[0], frame, depth)?.int();
        if op == "&&" {
            return if l == 0 {
                Ok(0)
            } else {
                Ok(self.eval(&n.kids[1], frame, depth)?.int())
            };
        }
        if op == "||" {
            return if l != 0 {
                Ok(1)
            } else {
                Ok(self.eval(&n.kids[1], frame, depth)?.int())
            };
        }
        let r = self.eval(&n.kids[1], frame, depth)?.int();
        Ok(match op {
            "+" => l.wrapping_add(r),
            "-" => l.wrapping_sub(r),
            "*" => l.wrapping_mul(r),
            "/" | "%" if r == 0 => return self.trap("division by zero".to_string(), n),
            "/" => l.wrapping_div(r),
            "%" => l.wrapping_rem(r),
            "==" => i64::from(l == r),
            "!=" => i64::from(l != r),
            "<" => i64::from(l < r),
            "<=" => i64::from(l <= r),
            ">" => i64::from(l > r),
            ">=" => i64::from(l >= r),
            other => panic!("interpreter: unknown operator {other}"),
        })
    }
}
