//! What the code generator reads: functions over 64-bit words.
//!
//! Lowering turns the typed tree into this form. There are no types, names or
//! scopes left: a value is one or more words, a variable is a numbered local, and
//! everything that lives in memory is reached through an explicit address.
//!
//! Expressions are evaluated left to right. Reading a word local has no effect,
//! so the code generator may do it late; everything else happens in order.

/// Index into [`Func::locals`].
pub type Local = usize;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bin {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    /// Shift amounts count modulo 64.
    Shl,
    /// Arithmetic shift: copies the sign.
    Shr,
    /// Logical shift: fills with zeros.
    Ushr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    FAdd,
    FSub,
    FMul,
    FDiv,
    FEq,
    FNe,
    FLt,
    FLe,
    FGt,
    FGe,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Un {
    Neg,
    /// Every bit flipped.
    BitNot,
    /// 0 becomes 1 and 1 becomes 0.
    Not,
    FNeg,
    /// `i64` to `f64`, rounding to nearest.
    ToFloat,
    /// `f64` to `i64`, toward zero; the caller has checked the range.
    ToInt,
    Sqrt,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Callee {
    /// A compiled function, by symbol.
    Fn(String),
    /// A routine of the runtime stubs.
    Rt(crate::asm::Rt),
    /// The function whose address the local holds.
    Local(Local),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Expr {
    Const(i64),
    /// The value of a word local.
    Get(Local),
    /// The address `offset` bytes into a block local.
    Addr(Local, i32),
    /// The address of a function.
    FnAddr(String),
    /// The address of a text object in read-only data.
    Text(String),
    /// The address of the record that says which function this is, for the
    /// message of a runtime error.
    Site,
    /// The word at an address plus an offset in bytes.
    Load(Box<Expr>, i32),
    /// The byte at an address plus an offset.
    LoadByte(Box<Expr>, i32),
    /// The address of element `index` of the object `{len, elements}` at `base`.
    /// Elements are `stride` words apart. An index out of range is a runtime error.
    Elem {
        base: Box<Expr>,
        index: Box<Expr>,
        stride: u32,
        line: u32,
    },
    /// Byte `index` of the object `{len, bytes}` at `base`, checked the same way.
    Byte {
        base: Box<Expr>,
        index: Box<Expr>,
        line: u32,
    },
    Un(Un, Box<Expr>),
    Bin(Bin, Box<Expr>, Box<Expr>),
    /// Signed quotient or remainder; dividing by zero is a runtime error.
    Div {
        remainder: bool,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        line: u32,
    },
    /// Short-circuit `&&` and `||` of 0/1 words.
    All(Box<Expr>, Box<Expr>),
    Any(Box<Expr>, Box<Expr>),
    Call(Callee, Vec<Expr>),
    /// Runs the statements, then evaluates the expression.
    Seq(Vec<Stmt>, Box<Expr>),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Stmt {
    Set(Local, Expr),
    /// Stores a word at an address plus an offset. The value is evaluated first.
    Store {
        at: Expr,
        offset: i32,
        value: Expr,
    },
    StoreByte {
        at: Expr,
        value: Expr,
    },
    /// Stores one word `count` times, `step` bytes apart, into a block local.
    Fill {
        local: Local,
        offset: i32,
        count: usize,
        step: i32,
        value: Expr,
    },
    Do(Expr),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    /// `while cond { body }`; `next` runs after the body and after `Continue`.
    Loop {
        cond: Expr,
        body: Vec<Stmt>,
        next: Vec<Stmt>,
    },
    /// Leaves the innermost loop.
    Break,
    /// Goes on with the innermost loop.
    Continue,
    Return(Option<Expr>),
}

/// One function, ready for code generation.
#[derive(Clone, PartialEq, Debug)]
pub struct Func {
    /// The symbol calls refer to.
    pub symbol: String,
    /// The name a runtime error gives the function.
    pub title: String,
    /// Word locals that receive the arguments.
    pub params: Vec<Local>,
    /// Size of each local: 0 for a word that may live in a register, `n` for a
    /// block of `n` words in the frame.
    pub locals: Vec<usize>,
    pub body: Vec<Stmt>,
}

impl Expr {
    pub fn load(self, offset: i32) -> Expr {
        match self {
            // Fold constant offsets into the instruction.
            Expr::Bin(Bin::Add, base, by) => match *by {
                Expr::Const(c) => match i32::try_from(c).ok().and_then(|c| c.checked_add(offset)) {
                    Some(sum) => Expr::Load(base, sum),
                    None => Expr::Load(
                        Box::new(Expr::Bin(Bin::Add, base, Box::new(Expr::Const(c)))),
                        offset,
                    ),
                },
                by => Expr::Load(Box::new(Expr::Bin(Bin::Add, base, Box::new(by))), offset),
            },
            other => Expr::Load(Box::new(other), offset),
        }
    }

    pub fn bin(op: Bin, lhs: Expr, rhs: Expr) -> Expr {
        Expr::Bin(op, Box::new(lhs), Box::new(rhs))
    }

    pub fn call(symbol: &str, args: Vec<Expr>) -> Expr {
        Expr::Call(Callee::Fn(symbol.to_string()), args)
    }

    /// `stmts`, then this expression; the expression alone when there are none.
    pub fn after(self, stmts: Vec<Stmt>) -> Expr {
        if stmts.is_empty() {
            self
        } else {
            Expr::Seq(stmts, Box::new(self))
        }
    }

    /// Whether evaluating this calls a function, which overwrites the argument
    /// registers and may write to any memory whose address was handed out.
    pub fn has_call(&self) -> bool {
        match self {
            Expr::Const(_)
            | Expr::Get(_)
            | Expr::Addr(..)
            | Expr::FnAddr(_)
            | Expr::Text(_)
            | Expr::Site => false,
            Expr::Load(e, _) | Expr::LoadByte(e, _) | Expr::Un(_, e) => e.has_call(),
            Expr::Elem { base, index, .. } | Expr::Byte { base, index, .. } => {
                base.has_call() || index.has_call()
            }
            Expr::Bin(_, l, r) | Expr::All(l, r) | Expr::Any(l, r) => l.has_call() || r.has_call(),
            Expr::Div { lhs, rhs, .. } => lhs.has_call() || rhs.has_call(),
            Expr::Call(..) => true,
            Expr::Seq(stmts, e) => stmts.iter().any(Stmt::has_call) || e.has_call(),
        }
    }

    /// Whether evaluating this writes to a local or to memory without a call.
    pub fn has_seq(&self) -> bool {
        match self {
            Expr::Const(_)
            | Expr::Get(_)
            | Expr::Addr(..)
            | Expr::FnAddr(_)
            | Expr::Text(_)
            | Expr::Site => false,
            Expr::Load(e, _) | Expr::LoadByte(e, _) | Expr::Un(_, e) => e.has_seq(),
            Expr::Elem { base, index, .. } | Expr::Byte { base, index, .. } => {
                base.has_seq() || index.has_seq()
            }
            Expr::Bin(_, l, r) | Expr::All(l, r) | Expr::Any(l, r) => l.has_seq() || r.has_seq(),
            Expr::Div { lhs, rhs, .. } => lhs.has_seq() || rhs.has_seq(),
            Expr::Call(_, args) => args.iter().any(Expr::has_seq),
            Expr::Seq(..) => true,
        }
    }

    /// Calls `f` on every local this reads, writes or takes the address of.
    pub fn locals(&self, f: &mut dyn FnMut(Local)) {
        match self {
            Expr::Const(_) | Expr::FnAddr(_) | Expr::Text(_) | Expr::Site => {}
            Expr::Get(l) | Expr::Addr(l, _) => f(*l),
            Expr::Load(e, _) | Expr::LoadByte(e, _) | Expr::Un(_, e) => e.locals(f),
            Expr::Elem { base, index, .. } | Expr::Byte { base, index, .. } => {
                base.locals(f);
                index.locals(f);
            }
            Expr::Bin(_, l, r) | Expr::All(l, r) | Expr::Any(l, r) => {
                l.locals(f);
                r.locals(f);
            }
            Expr::Div { lhs, rhs, .. } => {
                lhs.locals(f);
                rhs.locals(f);
            }
            Expr::Call(callee, args) => {
                if let Callee::Local(l) = callee {
                    f(*l);
                }
                args.iter().for_each(|a| a.locals(f));
            }
            Expr::Seq(stmts, e) => {
                stmts.iter().for_each(|s| s.locals(f));
                e.locals(f);
            }
        }
    }
}

impl Stmt {
    fn has_call(&self) -> bool {
        let block = |b: &[Stmt]| b.iter().any(Stmt::has_call);
        match self {
            Stmt::Set(_, e) | Stmt::Do(e) | Stmt::Fill { value: e, .. } => e.has_call(),
            Stmt::Store { at, value, .. } | Stmt::StoreByte { at, value } => {
                at.has_call() || value.has_call()
            }
            Stmt::If(c, a, b) => c.has_call() || block(a) || block(b),
            Stmt::Loop { cond, body, next } => cond.has_call() || block(body) || block(next),
            Stmt::Break | Stmt::Continue => false,
            Stmt::Return(e) => e.as_ref().is_some_and(Expr::has_call),
        }
    }

    fn locals(&self, f: &mut dyn FnMut(Local)) {
        match self {
            Stmt::Set(l, e) => {
                f(*l);
                e.locals(f);
            }
            Stmt::Do(e) => e.locals(f),
            Stmt::Fill { local, value, .. } => {
                f(*local);
                value.locals(f);
            }
            Stmt::Store { at, value, .. } | Stmt::StoreByte { at, value } => {
                value.locals(f);
                at.locals(f);
            }
            Stmt::If(c, a, b) => {
                c.locals(f);
                a.iter().chain(b).for_each(|s| s.locals(f));
            }
            Stmt::Loop { cond, body, next } => {
                cond.locals(f);
                body.iter().chain(next).for_each(|s| s.locals(f));
            }
            Stmt::Break | Stmt::Continue => {}
            Stmt::Return(e) => {
                if let Some(e) = e {
                    e.locals(f);
                }
            }
        }
    }
}
