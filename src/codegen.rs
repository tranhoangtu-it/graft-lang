//! Backend: IR -> x86-64, in a single pass per function.
//!
//! Conventions: expression values travel in `rax`; `rcx` and `rdx` are scratch. A
//! function of one to four parameters gets them in `rdi`, `rsi`, `r8` and `r9` and
//! moves each to its home on entry; with more, the arguments are evaluated left to
//! right into the caller's outgoing area, so parameter `i` is at `[rbp+16+8*i]`,
//! and the caller pops them. The runtime stubs keep the stack convention. Results
//! come back in `rax`.
//!
//! Variables: the hottest ones (uses weighted by loop depth) live in callee-saved
//! registers `rbx`, `r12`-`r15`, which the runtime stubs never touch; the rest
//! live in `[rbp-8*(slot+1)]`. Used registers are saved in the first frame slots.
//! `xmm10` to `xmm15` belong to the caller too: the code of a release build, see
//! `optimize.rs`, calls functions that are compiled here and keeps numbers in them.
//!
//! Code shape: operands (constants, variables) are used in place instead of going
//! through a push/pop pair, comparisons feed conditional jumps directly instead
//! of materialising a 0/1 first, and what happens on a runtime error is moved out
//! of the way, behind the function.

use crate::asm::{Alu, Asm, Cc, Label, Mem, Opd, Reg, Reloc, Rt, Shift, Sse, Target};
use crate::instance::Instance;
use crate::ir::{Bin, Callee, Cell, Expr, Func, Local, Stmt, Un};
use crate::link::FOREIGN;
use crate::lower::Word;

mod data;
mod divide;
mod doors;
mod memory;
mod plan;
mod tail;

pub(crate) use data::{push_text, Data};
pub(crate) use divide::magic;
use doors::Way;
pub(crate) use plan::register_args;
use plan::{plan, Plan, ARG_REGS, VAR_REGS};
pub(crate) use tail::points_into_frame;

pub struct FnCode {
    pub name: String,
    pub code: Vec<u8>,
    pub relocs: Vec<Reloc>,
    /// Read-only data this function refers to (text objects and tables), 8-byte
    /// aligned pieces.
    pub data: Vec<u8>,
    /// Words in `data` that hold addresses, and how far into `data` they point. The
    /// linker writes them.
    pub pointers: Vec<(usize, usize)>,
    /// What it uses that is not a plain function of the program.
    pub needs: Vec<Instance>,
    /// Where its record for runtime errors is in `data`, if it can have one:
    /// the line it starts on and the distance to the name of its file, both
    /// written by the linker, and its own name as a text.
    pub site: Option<usize>,
    /// The same for a release build, where the code of a function can have parts of others.
    pub records: Vec<Record>,
    /// For a table, which has no code: where in `data` the address points.
    pub table: Option<usize>,
    /// Functions it uses as values, by symbol.
    pub values: Vec<String>,
    /// Words in `data` that hold the address of a place in `code`.
    pub entries: Vec<(usize, usize)>,
    /// Whether it is other code in a program with threads.
    pub knows_threads: bool,
    /// The loops that later code can take over: what they need, which is empty for one that
    /// nobody can take over, and where in `code` one that comes from earlier code comes in.
    pub doors: Vec<(String, usize)>,
    /// The functions of other libraries it calls, see [`crate::link::foreign_symbol`].
    pub foreign: Vec<String>,
    /// Words in `data` that hold the address of the code of another function, by its symbol.
    pub functions: Vec<(usize, String)>,
    /// Its lambdas that later code can take the place of: the symbol, what both have to agree
    /// about, and where in `code` it starts.
    pub lambdas: Vec<(String, String, usize)>,
    /// Words in `data` that hold the address of a table, by its symbol.
    pub tables: Vec<(usize, String)>,
    /// Where it was when it was compiled.
    pub file: u32,
    pub line: u32,
}

/// The record of a function: where it is in the data, and the place it was written.
pub struct Record {
    pub at: usize,
    pub file: u32,
    pub line: u32,
}

const PAGE: usize = 4096;

/// Where a local lives.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Loc {
    Reg(Reg),
    /// `[rbp+disp]`
    Slot(i32),
    /// Several words, the first one at `[rbp+disp]`.
    Block(i32),
}

fn slot_disp(slot: usize) -> i32 {
    -(8 * (slot as i32 + 1))
}

fn param_disp(i: usize) -> i32 {
    16 + 8 * i as i32
}

/// Why a program stops, with the operands that say more about it.
enum Fault {
    Index { object: Mem, index: Opd },
    DivideByZero,
}

pub(crate) const INDEX_ERROR: &str = "__index_error";
pub(crate) const DIVIDE_ERROR: &str = "__divide_error";

/// Code for a runtime error, emitted after the function.
struct ColdPath {
    at: Label,
    line: u32,
    fault: Fault,
}

/// What a function and its lambdas are written to together.
#[derive(Default)]
struct Output {
    a: Asm,
    data: Data,
    needs: Vec<Instance>,
    site: Option<usize>,
    values: Vec<String>,
    /// Words in the data that hold the address of a label.
    entries: Vec<(usize, Label)>,
    ways: Vec<Way>,
    foreign: Vec<String>,
    functions: Vec<(usize, String)>,
    lambdas: Vec<(String, String, Label)>,
}

struct Gen<'a> {
    a: Asm,
    func: &'a Func,
    locs: Vec<Loc>,
    /// Where the body starts: a call of the function itself in tail position jumps there.
    top: Label,
    epilogue: Label,
    /// Where `Break` and `Continue` go, innermost loop last.
    loops: Vec<(Label, Label)>,
    cold: Vec<ColdPath>,
    data: Data,
    needs: Vec<Instance>,
    site: Option<usize>,
    values: Vec<String>,
    entries: Vec<(usize, Label)>,
    /// Where the code of each of its lambdas starts.
    inner: Vec<Label>,
    /// One for each door.
    ways: Vec<Way>,
    foreign: Vec<String>,
    functions: Vec<(usize, String)>,
}

type Res = Result<(), String>;

/// The most words the variables of one function may take: 8 MiB, half of the stack.
pub(crate) const MAX_FRAME_SLOTS: usize = 1 << 20;

/// What a function says that takes `slots` words of the stack.
pub(crate) fn too_much_stack(symbol: &str, slots: usize) -> String {
    format!(
        "the variables of function `{symbol}` take {} KiB of stack; the limit is {} KiB. A `vec` keeps its elements elsewhere",
        slots.div_ceil(128),
        MAX_FRAME_SLOTS / 128
    )
}

/// Moves the stack pointer down. Windows commits the stack one guard page at a time, so
/// every page of a large piece is touched in order. The pointer moves along: older
/// Linux kernels do not let a program touch the stack far below it.
pub(crate) fn take_stack(a: &mut Asm, bytes: usize) {
    for _ in 0..bytes / PAGE {
        a.sub_rsp(PAGE as i32);
        a.probe_rsp(0);
    }
    match bytes % PAGE {
        0 => {}
        rest => a.sub_rsp(rest as i32),
    }
}

fn enter_frame(a: &mut Asm, plan: &Plan, saved: &[Reg]) {
    a.prologue();
    take_stack(a, 8 * (saved.len() + plan.memory_slots));
    doors::save_registers(a, saved);
}

/// Emits the entry of the function and says where each local lives.
fn enter(a: &mut Asm, f: &Func, plan: &Plan, saved: &[Reg]) -> Vec<Loc> {
    enter_frame(a, plan, saved);
    let in_regs = register_args(f.params.len());
    let mut next_slot = saved.len();
    let mut locs = vec![Loc::Slot(0); f.locals.len()];
    for (i, &l) in f.params.iter().enumerate() {
        locs[l] = match (plan.regs[l], in_regs) {
            (Some(r), true) => {
                a.mov_rr(r, ARG_REGS[i]);
                Loc::Reg(r)
            }
            (None, true) => {
                let disp = slot_disp(next_slot);
                next_slot += 1;
                a.store(disp, ARG_REGS[i]);
                Loc::Slot(disp)
            }
            (Some(r), false) => {
                a.load(r, param_disp(i));
                Loc::Reg(r)
            }
            (None, false) if f.doors.is_empty() => Loc::Slot(param_disp(i)),
            // A loop that comes in through a door has no such parameters.
            (None, false) => {
                let disp = slot_disp(next_slot);
                next_slot += 1;
                a.load(Reg::Rax, param_disp(i));
                a.store(disp, Reg::Rax);
                Loc::Slot(disp)
            }
        };
    }
    for (l, &words) in f.locals.iter().enumerate() {
        if f.params.contains(&l) {
            continue;
        }
        locs[l] = match plan.regs[l] {
            Some(r) => Loc::Reg(r),
            None => {
                next_slot += words.max(1);
                // Slots count downwards, so the last one taken has the lowest address.
                let disp = slot_disp(next_slot - 1);
                if words == 0 {
                    Loc::Slot(disp)
                } else {
                    Loc::Block(disp)
                }
            }
        };
    }
    if let Some(env) = f.env {
        match locs[env] {
            Loc::Reg(r) => a.mov_rr(r, Reg::R10),
            Loc::Slot(d) | Loc::Block(d) => a.store(d, Reg::R10),
        }
    }
    locs
}

pub fn gen_fn(f: &Func) -> Result<FnCode, String> {
    let mut out = Output {
        needs: f.needs.clone(),
        ..Output::default()
    };
    write_fn(f, &mut out)?;
    let entry = |(word, label): &(usize, Label)| Some((*word, out.a.position(*label)?));
    let entries = out.entries.iter().filter_map(entry).collect();
    let ways = f.doors.iter().zip(&out.ways);
    let doors = ways
        .map(|(d, way)| (d.key.clone(), out.a.position(way.comes_in).unwrap_or(0)))
        .collect();
    let lambdas = std::mem::take(&mut out.lambdas)
        .into_iter()
        .filter_map(|(symbol, key, start)| Some((symbol, key, out.a.position(start)?)))
        .collect();
    let (code, relocs) = out.a.finish()?;
    Ok(FnCode {
        name: f.symbol.clone(),
        code,
        relocs,
        data: out.data.bytes,
        pointers: out.data.pointers,
        needs: out.needs,
        site: out.site,
        records: Vec::new(),
        table: None,
        values: out.values,
        entries,
        knows_threads: f.knows_threads,
        doors,
        foreign: out.foreign,
        functions: out.functions,
        lambdas,
        tables: Vec::new(),
        file: 0,
        line: 0,
    })
}

/// Writes the code of a function, and after it that of its lambdas.
fn write_fn(f: &Func, out: &mut Output) -> Res {
    let plan = plan(f);
    if plan.memory_slots > MAX_FRAME_SLOTS {
        return Err(too_much_stack(&f.symbol, plan.memory_slots));
    }
    let saved: Vec<Reg> = VAR_REGS
        .iter()
        .copied()
        .filter(|r| plan.regs.contains(&Some(*r)))
        .collect();
    let mut a = std::mem::take(&mut out.a);
    let locs = enter(&mut a, f, &plan, &saved);
    let epilogue = a.new_label();
    let top = a.new_label();
    a.bind(top);
    let inner = f.inner.iter().map(|_| a.new_label()).collect();
    let ways: Vec<Way> = f
        .doors
        .iter()
        .map(|_| Way {
            goes_on: a.new_label(),
            comes_in: a.new_label(),
        })
        .collect();
    let mut g = Gen {
        a,
        func: f,
        locs,
        top,
        epilogue,
        loops: Vec::new(),
        cold: Vec::new(),
        data: std::mem::take(&mut out.data),
        needs: std::mem::take(&mut out.needs),
        site: out.site,
        values: std::mem::take(&mut out.values),
        entries: std::mem::take(&mut out.entries),
        inner,
        ways,
        foreign: std::mem::take(&mut out.foreign),
        functions: std::mem::take(&mut out.functions),
    };
    g.function_body(&f.body)?;
    g.a.bind(epilogue);
    for (i, r) in saved.iter().enumerate() {
        g.a.load(*r, slot_disp(i));
    }
    g.a.epilogue();
    g.cold_paths();
    doors::write_ways(&mut g.a, f, &plan, &saved, &g.locs, &g.ways);
    let inner = g.inner;
    *out = Output {
        a: g.a,
        data: g.data,
        needs: g.needs,
        site: g.site,
        values: g.values,
        entries: g.entries,
        ways: g.ways,
        foreign: g.foreign,
        functions: g.functions,
        lambdas: std::mem::take(&mut out.lambdas),
    };
    for (lambda, label) in f.inner.iter().zip(inner) {
        out.a.bind(label);
        if !lambda.key.is_empty() {
            let found = (lambda.symbol.clone(), lambda.key.clone(), label);
            out.lambdas.push(found);
        }
        let ways = std::mem::take(&mut out.ways);
        write_fn(lambda, out)?;
        out.ways = ways;
    }
    Ok(())
}

/// The data of a table that several functions use.
pub(crate) fn gen_table(symbol: String, cell: &Cell) -> FnCode {
    let mut data = Data::default();
    let at = data.object(cell);
    FnCode {
        name: symbol,
        code: Vec::new(),
        relocs: Vec::new(),
        data: data.bytes,
        pointers: data.pointers,
        needs: Vec::new(),
        site: None,
        records: Vec::new(),
        table: Some(at),
        values: Vec::new(),
        entries: Vec::new(),
        knows_threads: false,
        doors: Vec::new(),
        foreign: Vec::new(),
        functions: Vec::new(),
        lambdas: Vec::new(),
        tables: Vec::new(),
        file: u32::MAX,
        line: 0,
    }
}

/// The table that comes with a value whose type is known only when the program runs.
pub(crate) fn gen_object(symbol: String, words: &[Word], needs: Vec<Instance>) -> FnCode {
    let mut table = gen_table(symbol, &Cell::Words(Vec::new()));
    for word in words {
        let number = match word {
            Word::Number(v) => *v,
            Word::Code(function) => {
                table.functions.push((table.data.len(), function.clone()));
                0
            }
            Word::Table(other) => {
                table.tables.push((table.data.len(), other.clone()));
                0
            }
        };
        table.data.extend_from_slice(&number.to_le_bytes());
    }
    table.needs = needs;
    table
}

/// The condition that makes an integer comparison true; `None` for other operators.
pub(crate) fn int_condition(op: Bin) -> Option<Cc> {
    Some(match op {
        Bin::Eq => Cc::E,
        Bin::Ne => Cc::Ne,
        Bin::Lt => Cc::L,
        Bin::Le => Cc::Le,
        Bin::Gt => Cc::G,
        Bin::Ge => Cc::Ge,
        Bin::Ult => Cc::B,
        Bin::Ule => Cc::Be,
        Bin::Ugt => Cc::A,
        Bin::Uge => Cc::Ae,
        _ => return None,
    })
}

pub(crate) fn alu_of(op: Bin) -> Option<Alu> {
    Some(match op {
        Bin::Add => Alu::Add,
        Bin::Sub => Alu::Sub,
        Bin::And => Alu::And,
        Bin::Or => Alu::Or,
        Bin::Xor => Alu::Xor,
        _ => return None,
    })
}

pub(crate) fn sse_of(op: Bin) -> Option<Sse> {
    Some(match op {
        Bin::FAdd => Sse::Add,
        Bin::FSub => Sse::Sub,
        Bin::FMul => Sse::Mul,
        Bin::FDiv => Sse::Div,
        _ => return None,
    })
}

pub(crate) fn shift_of(op: Bin) -> Option<Shift> {
    Some(match op {
        Bin::Shl => Shift::Left,
        Bin::Shr => Shift::RightSigned,
        Bin::Ushr => Shift::Right,
        _ => return None,
    })
}

impl Gen<'_> {
    /// The code behind the function that reports runtime errors. Each place that
    /// can fail puts what it knows where the first arguments of the reporting
    /// function go; the rest is shared by all places with the same kind of error.
    fn cold_paths(&mut self) {
        let paths = std::mem::take(&mut self.cold);
        let (index, divide): (Vec<ColdPath>, Vec<ColdPath>) = paths
            .into_iter()
            .partition(|p| matches!(p.fault, Fault::Index { .. }));
        self.report(&index, INDEX_ERROR, Reg::R9);
        self.report(&divide, DIVIDE_ERROR, Reg::Rsi);
    }

    /// `site` is the register for the record of the function, the last argument.
    fn report(&mut self, paths: &[ColdPath], reporter: &'static str, site: Reg) {
        let Some(last) = paths.len().checked_sub(1) else {
            return;
        };
        let shared = self.a.new_label();
        for (i, p) in paths.iter().enumerate() {
            self.a.bind(p.at);
            let line = match p.fault {
                Fault::Index { object, index } => {
                    // Neither operand is ever in an argument register.
                    self.a.mov_opd(Reg::Rdi, index);
                    self.a.load_mem(Reg::Rsi, object);
                    Reg::R8
                }
                Fault::DivideByZero => Reg::Rdi,
            };
            match self.func.place {
                Some((l, _)) => self.load_local(line, l),
                None => self.a.mov_imm(line, i64::from(p.line)),
            }
            if i < last {
                self.a.jmp(shared);
            }
        }
        self.a.bind(shared);
        match self.func.place {
            Some((_, l)) => self.load_local(site, l),
            None => {
                let record = self.site();
                self.a.lea_data(site, record);
            }
        }
        self.need(Instance::Fn(reporter, &[]));
        self.a.call_func(reporter);
    }

    fn load_local(&mut self, to: Reg, local: Local) {
        match self.locs[local] {
            Loc::Reg(r) => self.a.mov_rr(to, r),
            Loc::Slot(d) | Loc::Block(d) => self.a.load(to, d),
        }
    }

    /// The symbol by which the newest code of a lambda is found, if it can get other code.
    fn newest(&self, lambda: usize) -> Option<String> {
        let lambda = self.func.inner.get(lambda)?;
        (!lambda.key.is_empty()).then(|| lambda.symbol.clone())
    }

    /// Offset in this function's data of the record that says which function
    /// this is, added on first use.
    fn site(&mut self) -> usize {
        *self.site.get_or_insert_with(|| {
            let data = &mut self.data.bytes;
            let at = data.len();
            data.extend_from_slice(&[0; 16]);
            push_text(data, &self.func.title);
            at
        })
    }

    /// Notes that the linker has to add a function of the runtime.
    fn need(&mut self, what: Instance) {
        if !self.needs.contains(&what) {
            self.needs.push(what);
        }
    }

    /// The value as an instruction operand, if it needs no code to produce. It
    /// may be read after anything else in the same expression, since nothing in an
    /// expression changes a word local.
    fn operand(&self, e: &Expr) -> Option<Opd> {
        match e {
            Expr::Const(v) => i32::try_from(*v).ok().map(Opd::Imm),
            Expr::Get(l) => match self.locs[*l] {
                Loc::Reg(r) => Some(Opd::Reg(r)),
                Loc::Slot(d) => Some(Opd::Mem(d)),
                Loc::Block(_) => None,
            },
            _ => None,
        }
    }

    /// Like `operand`, and also a word of a block in the frame when evaluating
    /// `past` first cannot change it.
    fn operand_past(&self, e: &Expr, past: &Expr) -> Option<Opd> {
        if let Expr::Load(at, offset) = e {
            if let Expr::Addr(l, first) = **at {
                if let Loc::Block(d) = self.locs[l] {
                    return (!past.has_call()).then(|| Opd::Mem(d + first + offset));
                }
            }
        }
        self.operand(e)
    }

    fn function_body(&mut self, body: &[Stmt]) -> Res {
        let Some((last, rest)) = body.split_last() else {
            return Ok(());
        };
        self.block(rest)?;
        match last {
            // The last `return` falls through into the epilogue.
            Stmt::Return(None) => Ok(()),
            Stmt::Return(Some(v)) => {
                if !self.tail_call(v)? {
                    self.expr(v)?;
                }
                Ok(())
            }
            other => self.stmt(other),
        }
    }

    fn block(&mut self, b: &[Stmt]) -> Res {
        b.iter().try_for_each(|s| self.stmt(s))
    }

    /// Evaluates `value` into a word local.
    fn set(&mut self, local: Local, value: &Expr) -> Res {
        match self.locs[local] {
            Loc::Reg(r) => {
                if self.accumulate(local, r, value)? {
                    return Ok(());
                }
                match self.operand(value) {
                    Some(o) => self.a.mov_opd(r, o),
                    None => {
                        self.expr(value)?;
                        self.a.mov_rr(r, Reg::Rax);
                    }
                }
            }
            Loc::Slot(d) => {
                self.expr(value)?;
                self.a.store(d, Reg::Rax);
            }
            Loc::Block(_) => return Err("internal error: assignment to a block".to_string()),
        }
        Ok(())
    }

    /// `x = x + e` (also `-`, `*` and the bit operators) on a register variable
    /// updates it in place.
    fn accumulate(&mut self, local: Local, reg: Reg, value: &Expr) -> Result<bool, String> {
        let Expr::Bin(op, lhs, rhs) = value else {
            return Ok(false);
        };
        let alu = alu_of(*op);
        if **lhs != Expr::Get(local) || (alu.is_none() && *op != Bin::Mul) {
            return Ok(false);
        }
        let src = match self.operand(rhs) {
            Some(o) => o,
            None => {
                self.expr(rhs)?;
                Opd::Reg(Reg::Rax)
            }
        };
        match alu {
            Some(alu) => self.a.alu_opd(alu, reg, src),
            None => self.a.imul_opd(reg, src),
        }
        Ok(true)
    }

    fn stmt(&mut self, s: &Stmt) -> Res {
        match s {
            Stmt::Set(l, e) => self.set(*l, e)?,
            Stmt::Store { at, offset, value } | Stmt::Poke { at, offset, value } => {
                self.store(at, *offset, value)?;
            }
            Stmt::StoreByte { at, value } => self.store_byte(at, value)?,
            Stmt::Fill {
                local,
                offset,
                count,
                step,
                value,
            } => self.fill(*local, *offset, *count, *step, value)?,
            Stmt::Do(e) => self.expr(e)?,
            Stmt::If(cond, yes, no) => {
                let else_l = self.a.new_label();
                self.jump_if(cond, false, else_l)?;
                self.block(yes)?;
                if no.is_empty() {
                    self.a.bind(else_l);
                } else {
                    let end_l = self.a.new_label();
                    self.a.jmp(end_l);
                    self.a.bind(else_l);
                    self.block(no)?;
                    self.a.bind(end_l);
                }
            }
            Stmt::Loop { cond, body, next } => self.loop_(cond, body, next)?,
            Stmt::Break(outwards) | Stmt::Continue(outwards) => {
                let (end, next) = *self
                    .loops
                    .iter()
                    .nth_back(*outwards)
                    .ok_or("internal error: a jump outside a loop")?;
                let leaves = matches!(s, Stmt::Break(_));
                self.a.jmp(if leaves { end } else { next });
            }
            Stmt::Return(value) => {
                match value {
                    Some(v) if self.tail_call(v)? => return Ok(()),
                    Some(v) => self.expr(v)?,
                    None => {}
                }
                let epilogue = self.epilogue;
                self.a.jmp(epilogue);
            }
            Stmt::Door(door) => self.door(*door)?,
        }
        Ok(())
    }

    /// The condition sits at the bottom: one jump per iteration instead of two.
    fn loop_(&mut self, cond: &Expr, body: &[Stmt], next: &[Stmt]) -> Res {
        let top = self.a.new_label();
        let next_l = self.a.new_label();
        let cond_l = self.a.new_label();
        let end = self.a.new_label();
        if !matches!(cond, Expr::Const(v) if *v != 0) {
            self.a.jmp(cond_l);
        }
        self.a.bind(top);
        self.loops.push((end, next_l));
        self.block(body)?;
        self.loops.pop();
        self.a.bind(next_l);
        self.block(next)?;
        self.a.bind(cond_l);
        if let Some(Stmt::Door(door)) = next.last() {
            let goes_on = self.ways[*door].goes_on;
            self.a.bind(goes_on);
        }
        self.jump_if(cond, true, top)?;
        self.a.bind(end);
        Ok(())
    }

    /// Jumps to `target` when the condition evaluates to `want`, else falls through.
    fn jump_if(&mut self, c: &Expr, want: bool, target: Label) -> Res {
        match c {
            Expr::Const(v) => {
                if (*v != 0) == want {
                    self.a.jmp(target);
                }
            }
            Expr::Un(Un::Not, e) => self.jump_if(e, !want, target)?,
            Expr::All(l, r) | Expr::Any(l, r) => {
                if matches!(c, Expr::All(..)) == want {
                    // `a && b` wanted true / `a || b` wanted false: the first side can veto.
                    let skip = self.a.new_label();
                    self.jump_if(l, !want, skip)?;
                    self.jump_if(r, want, target)?;
                    self.a.bind(skip);
                } else {
                    // Either side alone decides.
                    self.jump_if(l, want, target)?;
                    self.jump_if(r, want, target)?;
                }
            }
            _ => match self.condition(c)? {
                Some(cc) => self.a.jcc(if want { cc } else { cc.negate() }, target),
                None => {
                    self.expr(c)?;
                    self.a.test_rax_rax();
                    self.a.jcc(if want { Cc::Ne } else { Cc::E }, target);
                }
            },
        }
        Ok(())
    }

    /// Leaves lhs in `rax` and returns where rhs is: an operand, or `rcx` when
    /// it had to be computed.
    fn eval_pair(&mut self, l: &Expr, r: &Expr) -> Result<Opd, String> {
        if let Some(ro) = self.operand_past(r, l) {
            self.expr(l)?;
            return Ok(ro);
        }
        if let Some(lo) = self.operand_past(l, r) {
            self.expr(r)?;
            self.a.mov_rr(Reg::Rcx, Reg::Rax);
            self.a.mov_opd(Reg::Rax, lo);
        } else {
            self.expr(l)?;
            self.a.push_rax();
            self.expr(r)?;
            self.a.mov_rr(Reg::Rcx, Reg::Rax);
            self.a.pop_rax();
        }
        Ok(Opd::Reg(Reg::Rcx))
    }

    /// Leaves lhs in `xmm0` and rhs in `xmm1`.
    fn eval_float_pair(&mut self, l: &Expr, r: &Expr) -> Res {
        let o = self.eval_pair(l, r)?;
        self.a.mov_opd(Reg::Rcx, o);
        self.a.xmm0_from_rax();
        self.a.xmm1_from_rcx();
        Ok(())
    }

    /// Emits a comparison and returns the condition that means "true"; emits
    /// nothing and returns `None` for anything a condition cannot express.
    fn condition(&mut self, e: &Expr) -> Result<Option<Cc>, String> {
        let Expr::Bin(op, l, r) = e else {
            return Ok(None);
        };
        if let Some(cc) = int_condition(*op) {
            match (self.operand(l), self.operand(r)) {
                (Some(Opd::Reg(lr)), Some(ro)) => self.a.alu_opd(Alu::Cmp, lr, ro),
                _ => {
                    let o = self.eval_pair(l, r)?;
                    self.a.alu_opd(Alu::Cmp, Reg::Rax, o);
                }
            }
            return Ok(Some(cc));
        }
        // "Above" is false when either side is not a number, so the operands are
        // swapped for the less-than comparisons.
        let (swapped, cc) = match op {
            Bin::FGt => (false, Cc::A),
            Bin::FGe => (false, Cc::Ae),
            Bin::FLt => (true, Cc::A),
            Bin::FLe => (true, Cc::Ae),
            _ => return Ok(None),
        };
        self.eval_float_pair(l, r)?;
        if swapped {
            self.a.compare_xmm1_xmm0();
        } else {
            self.a.compare_xmm0_xmm1();
        }
        Ok(Some(cc))
    }

    fn expr(&mut self, e: &Expr) -> Res {
        match e {
            Expr::Const(v) => self.a.mov_imm(Reg::Rax, *v),
            Expr::Get(l) => match self.operand(e) {
                Some(o) => self.a.mov_opd(Reg::Rax, o),
                None => return Err(format!("internal error: value of block {l}")),
            },
            Expr::Text(text) => {
                let at = self.data.text_object(text);
                self.a.lea_data(Reg::Rax, at);
            }
            Expr::Site => {
                let at = self.site();
                self.a.lea_data(Reg::Rax, at);
            }
            Expr::Data(cell) => {
                let at = self.data.object(cell);
                self.a.lea_data(Reg::Rax, at);
            }
            Expr::Table(symbol) => {
                if symbol.starts_with(FOREIGN) && !self.foreign.contains(symbol) {
                    self.foreign.push(symbol.clone());
                }
                self.a.lea_target(Reg::Rax, Target::Table(symbol.clone()));
            }
            Expr::FnValue(symbol) => {
                if !self.values.contains(symbol) {
                    self.values.push(symbol.clone());
                }
                self.a.lea_target(Reg::Rax, Target::Value(symbol.clone()));
            }
            Expr::InnerValue(i) => {
                let at = self.data.bytes.len();
                self.data.bytes.extend_from_slice(&[0; 8]);
                match self.newest(*i) {
                    Some(symbol) => self.functions.push((at, symbol)),
                    None => self.entries.push((at, self.inner[*i])),
                }
                self.a.lea_data(Reg::Rax, at);
            }
            Expr::InnerCode(i) => match self.newest(*i) {
                Some(symbol) => self.a.lea_func(Reg::Rax, &symbol),
                None => self.a.lea_label(Reg::Rax, self.inner[*i]),
            },
            Expr::Addr(..) | Expr::Elem { .. } => {
                let m = self.address(e)?;
                self.a.lea_mem(Reg::Rax, m);
            }
            Expr::Load(at, offset) => {
                let m = self.address(at)?;
                self.a.load_mem(Reg::Rax, m.plus(*offset));
            }
            Expr::Len(at) => {
                let m = self.address(at)?;
                self.a.load_mem(Reg::Rax, m);
            }
            Expr::LoadByte(at, offset) => {
                let m = self.address(at)?;
                self.a.load_byte_mem(Reg::Rax, m.plus(*offset));
            }
            Expr::Byte { base, index, line } => self.byte(base, index, *line)?,
            Expr::Un(op, x) => {
                self.expr(x)?;
                self.unary(*op);
            }
            Expr::Bin(op, l, r) => self.binary(e, *op, l, r)?,
            Expr::Div {
                remainder,
                signed,
                lhs,
                rhs,
                line,
            } => match signed {
                true => self.divide(lhs, rhs, *remainder, *line)?,
                false => self.divide_unsigned(lhs, rhs, *remainder, *line)?,
            },
            Expr::All(l, r) | Expr::Any(l, r) => {
                // The left value is already the result when it decides.
                let end = self.a.new_label();
                self.expr(l)?;
                self.a.test_rax_rax();
                let decided = if matches!(e, Expr::All(..)) {
                    Cc::E
                } else {
                    Cc::Ne
                };
                self.a.jcc(decided, end);
                self.expr(r)?;
                self.a.bind(end);
            }
            Expr::Call(callee, args) => self.call(callee, args)?,
        }
        Ok(())
    }

    fn unary(&mut self, op: Un) {
        match op {
            Un::Neg => self.a.neg_rax(),
            Un::BitNot => self.a.not_rax(),
            Un::Not => self.a.xor_eax_1(),
            Un::FNeg => self.a.flip_sign_rax(),
            Un::ToFloat => {
                self.a.float_from_int();
                self.a.rax_from_xmm0();
            }
            Un::ToInt => {
                self.a.xmm0_from_rax();
                self.a.int_from_float();
            }
            Un::Sqrt => {
                self.a.xmm0_from_rax();
                self.a.sqrt_xmm0();
                self.a.rax_from_xmm0();
            }
        }
    }

    fn binary(&mut self, e: &Expr, op: Bin, l: &Expr, r: &Expr) -> Res {
        if let Some(alu) = alu_of(op) {
            let o = self.eval_pair(l, r)?;
            self.a.alu_opd(alu, Reg::Rax, o);
        } else if op == Bin::Mul {
            let o = self.eval_pair(l, r)?;
            self.a.imul_opd(Reg::Rax, o);
        } else if op == Bin::High {
            let o = self.eval_pair(l, r)?;
            self.a.mov_opd(Reg::Rcx, o);
            self.a.mul_wide(Reg::Rcx);
            self.a.mov_rax_rdx();
        } else if let Some(shift) = shift_of(op) {
            if let Expr::Const(by) = r {
                self.expr(l)?;
                self.a.shift_rax_imm(shift, (by & 63) as u8);
            } else {
                let o = self.eval_pair(l, r)?;
                self.a.mov_opd(Reg::Rcx, o);
                self.a.shift_rax_cl(shift);
            }
        } else if let Some(sse) = sse_of(op) {
            self.eval_float_pair(l, r)?;
            self.a.sse(sse);
            self.a.rax_from_xmm0();
        } else if let Some(cc) = self.condition(e)? {
            self.a.setcc_to_rax(cc);
        } else {
            // Equality of floats: two conditions at once, since NaN equals nothing.
            self.eval_float_pair(l, r)?;
            self.a.compare_xmm0_xmm1();
            self.a.float_equal_to_rax();
            if op == Bin::FNe {
                self.a.xor_eax_1();
            }
        }
        Ok(())
    }

    /// Runtime routines and functions of more than four parameters take their
    /// arguments on the stack, everything else in registers.
    fn call(&mut self, callee: &Callee, args: &[Expr]) -> Res {
        if matches!(callee, Callee::Rt(Rt::Heap)) {
            // Not worth a call: the linker knows the address.
            self.a.lea_bss(Reg::Rax, 0);
            return Ok(());
        }
        if let Callee::Rt(
            rt @ (Rt::ThreadHeap(_)
            | Rt::Swap
            | Rt::Cas
            | Rt::FetchAdd
            | Rt::Look
            | Rt::Divide
            | Rt::Pause),
        ) = callee
        {
            self.register_arguments(args)?;
            self.in_place(*rt);
            return Ok(());
        }
        if register_args(args.len()) && !matches!(callee, Callee::Rt(_)) {
            self.register_arguments(args)?;
            return self.call_target(callee);
        }
        let bytes = 8 * args.len();
        match args {
            [] => {}
            [arg] => {
                self.expr(arg)?;
                self.a.push_rax();
            }
            _ => {
                take_stack(&mut self.a, bytes);
                for (i, arg) in args.iter().enumerate() {
                    let disp = (8 * i) as i32;
                    match self.operand(arg) {
                        Some(Opd::Imm(v)) => self.a.store_rsp_imm(disp, v),
                        Some(Opd::Reg(r)) => self.a.store_rsp(disp, r),
                        _ => {
                            self.expr(arg)?;
                            self.a.store_rsp(disp, Reg::Rax);
                        }
                    }
                }
            }
        }
        self.call_target(callee)?;
        if bytes > 0 {
            self.a.add_rsp(bytes as i32);
        }
        Ok(())
    }

    /// A routine of a few instructions, with its arguments in `rdi`, `rsi` and `r8`.
    fn in_place(&mut self, rt: Rt) {
        if let Rt::ThreadHeap(os) = rt {
            return self.a.load_thread_state(Reg::Rax, os);
        }
        if rt == Rt::Divide {
            self.a.mov_rr(Reg::Rax, Reg::Rsi);
            self.a.mov_rr(Reg::Rdx, Reg::R8);
            return self.a.div_wide(Reg::Rdi);
        }
        if let Rt::Swap | Rt::Cas | Rt::FetchAdd = rt {
            self.a.mov_rr(Reg::Rax, Reg::Rsi);
        }
        self.a.in_place(rt, Reg::Rdi, Reg::R8);
    }
    /// Puts arguments into their registers.
    ///
    /// Without calls inside the arguments, each one is computed and moved
    /// straight into its register: evaluating an expression only touches `rax`,
    /// `rcx` and `rdx`, so the registers filled earlier stay intact. With a call
    /// inside some argument, which would overwrite them, every value is parked
    /// on the stack first and popped into its register just before the call.
    fn register_arguments(&mut self, args: &[Expr]) -> Res {
        if args.iter().any(Expr::has_call) {
            for arg in args {
                self.expr(arg)?;
                self.a.push_rax();
            }
            for reg in ARG_REGS[..args.len()].iter().rev() {
                self.a.pop_reg(*reg);
            }
            return Ok(());
        }
        for (arg, reg) in args.iter().zip(ARG_REGS) {
            match self.operand(arg) {
                Some(o) => self.a.mov_opd(reg, o),
                None => {
                    self.expr(arg)?;
                    self.a.mov_rr(reg, Reg::Rax);
                }
            }
        }
        Ok(())
    }

    fn call_target(&mut self, callee: &Callee) -> Res {
        match callee {
            Callee::Fn(symbol) => self.a.call_func(symbol),
            Callee::Rt(rt) => self.a.call_rt(*rt),
            Callee::Local(l) => {
                match self.locs[*l] {
                    Loc::Reg(r) => self.a.mov_rr(Reg::R10, r),
                    Loc::Slot(d) => self.a.load(Reg::R10, d),
                    Loc::Block(_) => return Err("internal error: call of a block".to_string()),
                }
                self.a.call_at_r10();
            }
        }
        Ok(())
    }
}
