//! Reference interpreter: runs the tree directly with the documented semantics
//! (wrapping i64 arithmetic, division by zero traps with exit code 101,
//! left-to-right evaluation, short-circuit `&&` / `||`). Compiled code is tested
//! against it as an independent oracle.
#![allow(dead_code)]

use std::collections::HashMap;

use graft::ast::{Kind, Node};

enum Stop {
    Trap,
    Limit,
}

type R<T> = Result<T, Stop>;

enum Flow {
    Next,
    Return(i64),
}

struct Frame {
    scopes: Vec<Vec<(String, i64)>>,
}

impl Frame {
    fn find(&mut self, name: &str) -> &mut i64 {
        for scope in self.scopes.iter_mut().rev() {
            if let Some((_, v)) = scope.iter_mut().rev().find(|(n, _)| n == name) {
                return v;
            }
        }
        panic!("interpreter: unresolved variable `{name}`");
    }
}

const STEP_LIMIT: u64 = 3_000_000;
const MAX_CALL_DEPTH: usize = 200;

struct Machine<'a> {
    fns: HashMap<&'a str, &'a Node>,
    out: String,
    steps: u64,
}

/// Returns (stdout, exit code), or `None` when the program runs past the step limit.
pub fn interpret(items: &[Node]) -> Option<(String, i32)> {
    let fns = items.iter().map(|f| (f.val.as_str(), f)).collect();
    let mut m = Machine {
        fns,
        out: String::new(),
        steps: 0,
    };
    match m.call("main", &[], 0) {
        Ok(_) => Some((m.out, 0)),
        Err(Stop::Trap) => Some((m.out, 101)),
        Err(Stop::Limit) => None,
    }
}

impl<'a> Machine<'a> {
    fn tick(&mut self) -> R<()> {
        self.steps += 1;
        if self.steps > STEP_LIMIT {
            Err(Stop::Limit)
        } else {
            Ok(())
        }
    }

    fn call(&mut self, name: &str, args: &[i64], depth: usize) -> R<i64> {
        self.tick()?;
        if name == "print" {
            self.out.push_str(&format!("{}\n", args[0]));
            return Ok(0);
        }
        if depth >= MAX_CALL_DEPTH {
            return Err(Stop::Limit);
        }
        let f = self.fns[name];
        let params = f.kids[0]
            .kids
            .iter()
            .zip(args)
            .map(|(p, a)| (p.val.clone(), *a))
            .collect();
        let mut frame = Frame {
            scopes: vec![params],
        };
        match self.block(&f.kids[3], &mut frame, depth)? {
            Flow::Return(v) => Ok(v),
            Flow::Next => Ok(0),
        }
    }

    fn block(&mut self, b: &Node, frame: &mut Frame, depth: usize) -> R<Flow> {
        frame.scopes.push(Vec::new());
        for s in &b.kids {
            if let Flow::Return(v) = self.stmt(s, frame, depth)? {
                frame.scopes.pop();
                return Ok(Flow::Return(v));
            }
        }
        frame.scopes.pop();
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
                *frame.find(&s.val) = v;
            }
            Kind::If => {
                if self.eval(&s.kids[0], frame, depth)? != 0 {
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
                while self.eval(&s.kids[0], frame, depth)? != 0 {
                    self.tick()?;
                    if let Flow::Return(v) = self.block(&s.kids[1], frame, depth)? {
                        return Ok(Flow::Return(v));
                    }
                }
            }
            Kind::Return => {
                let v = match s.kids.first() {
                    Some(e) => self.eval(e, frame, depth)?,
                    None => 0,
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

    fn eval(&mut self, n: &Node, frame: &mut Frame, depth: usize) -> R<i64> {
        match n.kind {
            Kind::Int => Ok(n.val.parse::<u64>().expect("literal") as i64),
            Kind::Bool => Ok(i64::from(n.val == "true")),
            Kind::Var => Ok(*frame.find(&n.val)),
            Kind::Unary => {
                let v = self.eval(&n.kids[0], frame, depth)?;
                Ok(if n.val == "-" {
                    v.wrapping_neg()
                } else {
                    v ^ 1
                })
            }
            Kind::Call => {
                let mut args = Vec::with_capacity(n.kids.len());
                for a in &n.kids {
                    args.push(self.eval(a, frame, depth)?);
                }
                self.call(&n.val, &args, depth + 1)
            }
            Kind::Binary => self.binary(n, frame, depth),
            other => panic!("interpreter: unexpected expression {}", other.name()),
        }
    }

    fn binary(&mut self, n: &Node, frame: &mut Frame, depth: usize) -> R<i64> {
        let op = n.val.as_str();
        let l = self.eval(&n.kids[0], frame, depth)?;
        if op == "&&" {
            return if l == 0 {
                Ok(0)
            } else {
                self.eval(&n.kids[1], frame, depth)
            };
        }
        if op == "||" {
            return if l != 0 {
                Ok(1)
            } else {
                self.eval(&n.kids[1], frame, depth)
            };
        }
        let r = self.eval(&n.kids[1], frame, depth)?;
        Ok(match op {
            "+" => l.wrapping_add(r),
            "-" => l.wrapping_sub(r),
            "*" => l.wrapping_mul(r),
            "/" if r == 0 => return Err(Stop::Trap),
            "/" => l.wrapping_div(r),
            "%" if r == 0 => return Err(Stop::Trap),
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
