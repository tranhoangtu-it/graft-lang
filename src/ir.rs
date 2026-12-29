//! What the code generator reads: functions over 64-bit words.
//!
//! Lowering turns the typed tree into this form. There are no types, names or
//! scopes left: a value is one or more words, a variable is a numbered local, and
//! everything that lives in memory is reached through an explicit address.
//!
//! Expressions are evaluated left to right. They contain no statements, so nothing
//! in an expression changes a word local, and the code generator may read one
//! late; everything else happens in order.

use crate::instance::Instance;

/// Index into [`Func::locals`].
pub type Local = usize;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Bin {
    Add,
    Sub,
    Mul,
    /// The upper 64 bits of the product of two numbers without a sign.
    High,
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
    /// The same for numbers without a sign.
    Ult,
    Ule,
    Ugt,
    Uge,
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

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Un {
    Neg,
    /// Every bit flipped.
    BitNot,
    /// 0 becomes 1 and 1 becomes 0.
    Not,
    FNeg,
    /// `i64` to `f64`, rounding to nearest.
    ToFloat,
    /// `f64` to `i64`, toward zero. What does not fit gives the smallest `i64`.
    ToInt,
    Sqrt,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Callee {
    /// A compiled function, by symbol.
    Fn(String),
    /// A routine of the runtime stubs.
    Rt(crate::asm::Rt),
    /// The function the local holds the value of.
    Local(Local),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Expr {
    Const(i64),
    /// The value of a word local.
    Get(Local),
    /// The address `offset` bytes into a block local.
    Addr(Local, i32),
    /// A function as a value: the address of a word that holds the address of its code.
    /// For a lambda the words after that one are what it uses from around it.
    FnValue(String),
    /// The same for a lambda of this function that uses nothing from around it.
    InnerValue(usize),
    /// The address of the code of a lambda of this function.
    InnerCode(usize),
    /// The address of a text object in read-only data.
    Text(String),
    /// The address of a list or of plain words in read-only data.
    Data(Box<Cell>),
    /// The address of a table that belongs to no single function, by its symbol.
    Table(String),
    /// The address of the record that says which function this is, for the
    /// message of a runtime error.
    Site,
    /// The word at an address plus an offset in bytes.
    Load(Box<Expr>, i32),
    /// The length word of the list or text at an address. Only a `Stmt::Poke` changes one, so
    /// it is the same before and after any other store.
    Len(Box<Expr>),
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
    /// Quotient or remainder; dividing by zero is a runtime error.
    Div {
        remainder: bool,
        signed: bool,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        line: u32,
    },
    /// Short-circuit `&&` and `||` of 0/1 words.
    All(Box<Expr>, Box<Expr>),
    Any(Box<Expr>, Box<Expr>),
    Call(Callee, Vec<Expr>),
}

/// A word of read-only data.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Cell {
    Word(i64),
    /// The address of a text object.
    Text(String),
    /// The address of the length word of a list, with the words of its elements.
    List(i64, Vec<Cell>),
    /// The address of the first of these words.
    Words(Vec<Cell>),
}

impl Cell {
    /// How many words it takes, with those it points to.
    pub fn size(&self) -> usize {
        match self {
            Cell::Word(_) => 1,
            Cell::Text(t) => 2 + t.len() / 8,
            Cell::List(_, cells) | Cell::Words(cells) => {
                2 + cells.iter().map(Cell::size).sum::<usize>()
            }
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Stmt {
    Set(Local, Expr),
    /// Stores a word of a value at an address plus an offset. The value is evaluated first.
    Store {
        at: Expr,
        offset: i32,
        value: Expr,
    },
    /// The same for a word that can be anything, such as the length of a list.
    Poke {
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
    /// Leaves the innermost loop, or the one that many loops around it.
    Break(usize),
    /// Goes on with the next round of it.
    Continue(usize),
    Return(Option<Expr>),
    /// Goes on in later code of this function, if there is some: the last statement of the
    /// `next` of a loop, see [`Func::doors`].
    Door(usize),
}

/// A place in a function where a loop that is running can be taken over by later code.
#[derive(Clone, PartialEq, Debug)]
pub struct Door {
    /// Two loops with the same key can stand for each other.
    pub key: String,
    /// The word locals that go through it.
    pub words: Vec<Local>,
    /// The block they are written to.
    pub record: Local,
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
    /// The locals that hold the line and the record to blame for runtime errors,
    /// in a function that was told by its caller.
    pub place: Option<(Local, Local)>,
    /// What it calls that is not a plain function of the program.
    pub needs: Vec<Instance>,
    /// Its lambdas.
    pub inner: Vec<Func>,
    /// For a lambda, the local that gets its own value, to find by it what it uses from
    /// around it.
    pub env: Option<Local>,
    /// Whether it is another function in a program with threads.
    pub knows_threads: bool,
    /// The loops that later code can take over.
    pub doors: Vec<Door>,
    /// For a lambda that later code can take the place of, what both have to agree about: what
    /// it is handed, what it gives, and what it uses from around it.
    pub key: String,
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

    /// The length of the list or text this is the address of.
    pub fn len(self) -> Expr {
        Expr::Len(Box::new(self))
    }

    /// `lhs op rhs`, worked out right here where that is trivial.
    pub fn bin(op: Bin, lhs: Expr, rhs: Expr) -> Expr {
        match (op, &lhs, &rhs) {
            (Bin::Add, Expr::Const(a), Expr::Const(b)) => return Expr::Const(a.wrapping_add(*b)),
            (Bin::Mul, Expr::Const(a), Expr::Const(b)) => return Expr::Const(a.wrapping_mul(*b)),
            (Bin::Eq, Expr::Const(a), Expr::Const(b)) => return Expr::Const(i64::from(a == b)),
            (Bin::Ne, Expr::Const(a), Expr::Const(b)) => return Expr::Const(i64::from(a != b)),
            (Bin::Add | Bin::Sub, _, Expr::Const(0)) | (Bin::Mul, _, Expr::Const(1)) => return lhs,
            (Bin::Mul, Expr::Const(1), _) => return rhs,
            _ => {}
        }
        Expr::Bin(op, Box::new(lhs), Box::new(rhs))
    }

    /// 1 for 0 and 0 for 1.
    pub fn negated(self) -> Expr {
        match self {
            Expr::Const(v) => Expr::Const(i64::from(v == 0)),
            other => Expr::Un(Un::Not, Box::new(other)),
        }
    }

    pub fn call(symbol: &str, args: Vec<Expr>) -> Expr {
        Expr::Call(Callee::Fn(symbol.to_string()), args)
    }

    pub fn routine(rt: crate::asm::Rt, args: Vec<Expr>) -> Expr {
        Expr::Call(Callee::Rt(rt), args)
    }

    /// Whether evaluating this calls a function, which overwrites the argument
    /// registers and may write to any memory whose address was handed out.
    pub fn has_call(&self) -> bool {
        match self {
            Expr::Const(_)
            | Expr::Get(_)
            | Expr::Addr(..)
            | Expr::FnValue(_)
            | Expr::InnerValue(_)
            | Expr::InnerCode(_)
            | Expr::Text(_)
            | Expr::Data(_)
            | Expr::Table(_)
            | Expr::Site => false,
            Expr::Load(e, _) | Expr::LoadByte(e, _) | Expr::Len(e) | Expr::Un(_, e) => e.has_call(),
            Expr::Elem { base, index, .. } | Expr::Byte { base, index, .. } => {
                base.has_call() || index.has_call()
            }
            Expr::Bin(_, l, r) | Expr::All(l, r) | Expr::Any(l, r) => l.has_call() || r.has_call(),
            Expr::Div { lhs, rhs, .. } => lhs.has_call() || rhs.has_call(),
            Expr::Call(..) => true,
        }
    }

    /// Calls `f` on every local this reads, writes or takes the address of.
    pub fn locals(&self, f: &mut dyn FnMut(Local)) {
        match self {
            Expr::Const(_)
            | Expr::FnValue(_)
            | Expr::InnerValue(_)
            | Expr::InnerCode(_)
            | Expr::Text(_)
            | Expr::Data(_)
            | Expr::Table(_)
            | Expr::Site => {}
            Expr::Get(l) | Expr::Addr(l, _) => f(*l),
            Expr::Load(e, _) | Expr::LoadByte(e, _) | Expr::Len(e) | Expr::Un(_, e) => e.locals(f),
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
        }
    }
}
