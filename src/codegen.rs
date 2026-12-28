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
//!
//! Code shape: operands (constants, variables) are used in place instead of going
//! through a push/pop pair, comparisons feed conditional jumps directly instead
//! of materialising a 0/1 first, and what happens on a runtime error is moved out
//! of the way, behind the function.

use std::collections::HashMap;

use crate::asm::{Alu, Asm, Cc, Label, Mem, Opd, Reg, Reloc, Shift, Sse};
use crate::instance::Instance;
use crate::ir::{Bin, Callee, Cell, Expr, Func, Local, Stmt, Un};

mod memory;
mod plan;
mod tail;

pub(crate) use memory::push_text;
use plan::{plan, register_args, Plan, ARG_REGS, VAR_REGS};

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
    /// Where it was when it was compiled.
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

// ---- division by constants --------------------------------------------------

/// Multiplier and shift that turn signed division by `d` into a high multiply
/// (Hacker's Delight, "magic number for signed division"). Valid for |d| >= 2.
fn magic(d: i64) -> (i64, u32) {
    const TWO63: u64 = 1 << 63;
    let ad = d.unsigned_abs();
    let t = TWO63 + ((d as u64) >> 63);
    let anc = t - 1 - t % ad;
    let mut p = 63u32;
    let (mut q1, mut r1) = (TWO63 / anc, TWO63 % anc);
    let (mut q2, mut r2) = (TWO63 / ad, TWO63 % ad);
    loop {
        p += 1;
        q1 = q1.wrapping_mul(2);
        r1 = r1.wrapping_mul(2);
        if r1 >= anc {
            q1 = q1.wrapping_add(1);
            r1 -= anc;
        }
        q2 = q2.wrapping_mul(2);
        r2 = r2.wrapping_mul(2);
        if r2 >= ad {
            q2 = q2.wrapping_add(1);
            r2 -= ad;
        }
        let delta = ad - r2;
        if !(q1 < delta || (q1 == delta && r1 == 0)) {
            break;
        }
    }
    let m = q2.wrapping_add(1) as i64;
    (if d < 0 { m.wrapping_neg() } else { m }, p - 64)
}

// ---- code generation ------------------------------------------------------

/// Why a program stops, with the operands that say more about it.
enum Fault {
    Index { object: Mem, index: Opd },
    DivideByZero,
}

const INDEX_ERROR: &str = "__index_error";
const DIVIDE_ERROR: &str = "__divide_error";

/// Code for a runtime error, emitted after the function.
struct ColdPath {
    at: Label,
    line: u32,
    fault: Fault,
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
    data: Vec<u8>,
    pointers: Vec<(usize, usize)>,
    /// Offset in `data` of each text object already emitted.
    texts: HashMap<String, usize>,
    /// The same for lists and other words.
    objects: HashMap<Cell, usize>,
    needs: Vec<Instance>,
    site: Option<usize>,
}

type Res = Result<(), String>;

/// The most words the variables of one function may take: 8 MiB, half of the stack.
const MAX_FRAME_SLOTS: usize = 1 << 20;

/// Emits the entry of the function and says where each local lives.
fn enter(a: &mut Asm, f: &Func, plan: &Plan, saved: &[Reg]) -> Vec<Loc> {
    let frame_slots = saved.len() + plan.memory_slots;
    let frame_bytes = 8 * frame_slots;
    a.prologue();
    // Windows commits stack one guard page at a time: touch every page of a big
    // frame in order before using it.
    for page in 1..=frame_bytes / PAGE {
        a.probe_rsp(-((page * PAGE) as i32));
    }
    if frame_slots > 0 {
        a.sub_rsp(frame_bytes as i32);
    }
    for (i, r) in saved.iter().enumerate() {
        a.store(slot_disp(i), *r);
    }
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
            (None, false) => Loc::Slot(param_disp(i)),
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
    locs
}

pub fn gen_fn(f: &Func) -> Result<FnCode, String> {
    let plan = plan(f);
    if plan.memory_slots > MAX_FRAME_SLOTS {
        return Err(format!(
            "the variables of function `{}` take {} MiB of stack; the limit is {} MiB. A `vec` keeps its elements elsewhere",
            f.symbol,
            plan.memory_slots >> 17,
            MAX_FRAME_SLOTS >> 17
        ));
    }
    let saved: Vec<Reg> = VAR_REGS
        .iter()
        .copied()
        .filter(|r| plan.regs.contains(&Some(*r)))
        .collect();
    let mut a = Asm::new();
    let locs = enter(&mut a, f, &plan, &saved);
    let epilogue = a.new_label();
    let top = a.new_label();
    a.bind(top);
    let mut g = Gen {
        a,
        func: f,
        locs,
        top,
        epilogue,
        loops: Vec::new(),
        cold: Vec::new(),
        data: Vec::new(),
        pointers: Vec::new(),
        texts: HashMap::new(),
        objects: HashMap::new(),
        needs: f.needs.clone(),
        site: None,
    };
    g.function_body(&f.body)?;
    g.a.bind(epilogue);
    for (i, r) in saved.iter().enumerate() {
        g.a.load(*r, slot_disp(i));
    }
    g.a.epilogue();
    g.cold_paths();
    let (code, relocs) = g.a.finish()?;
    Ok(FnCode {
        name: f.symbol.clone(),
        code,
        relocs,
        data: g.data,
        pointers: g.pointers,
        needs: g.needs,
        site: g.site,
        file: 0,
        line: 0,
    })
}

/// The condition that makes an integer comparison true; `None` for other operators.
fn int_condition(op: Bin) -> Option<Cc> {
    Some(match op {
        Bin::Eq => Cc::E,
        Bin::Ne => Cc::Ne,
        Bin::Lt => Cc::L,
        Bin::Le => Cc::Le,
        Bin::Gt => Cc::G,
        Bin::Ge => Cc::Ge,
        _ => return None,
    })
}

fn alu_of(op: Bin) -> Option<Alu> {
    Some(match op {
        Bin::Add => Alu::Add,
        Bin::Sub => Alu::Sub,
        Bin::And => Alu::And,
        Bin::Or => Alu::Or,
        Bin::Xor => Alu::Xor,
        _ => return None,
    })
}

fn sse_of(op: Bin) -> Option<Sse> {
    Some(match op {
        Bin::FAdd => Sse::Add,
        Bin::FSub => Sse::Sub,
        Bin::FMul => Sse::Mul,
        Bin::FDiv => Sse::Div,
        _ => return None,
    })
}

fn shift_of(op: Bin) -> Option<Shift> {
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

    /// Offset in this function's data of the record that says which function
    /// this is, added on first use.
    fn site(&mut self) -> usize {
        *self.site.get_or_insert_with(|| {
            let at = self.data.len();
            self.data.extend_from_slice(&[0; 16]);
            push_text(&mut self.data, &self.func.title);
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
            Stmt::Store { at, offset, value } => self.store(at, *offset, value)?,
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
            Stmt::Break | Stmt::Continue => {
                let (end, next) = *self
                    .loops
                    .last()
                    .ok_or("internal error: a jump outside a loop")?;
                self.a.jmp(if *s == Stmt::Break { end } else { next });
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
                let at = self.text_object(text);
                self.a.lea_data(Reg::Rax, at);
            }
            Expr::Site => {
                let at = self.site();
                self.a.lea_data(Reg::Rax, at);
            }
            Expr::Data(cell) => {
                let at = self.object(cell);
                self.a.lea_data(Reg::Rax, at);
            }
            Expr::FnAddr(symbol) => self.a.lea_func(Reg::Rax, symbol),
            Expr::Addr(..) | Expr::Elem { .. } => {
                let m = self.address(e)?;
                self.a.lea_mem(Reg::Rax, m);
            }
            Expr::Load(at, offset) => {
                let m = self.address(at)?;
                self.a.load_mem(Reg::Rax, m.plus(*offset));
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
                lhs,
                rhs,
                line,
            } => self.divide(lhs, rhs, *remainder, *line)?,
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
        if register_args(args.len()) && !matches!(callee, Callee::Rt(_)) {
            self.register_arguments(args)?;
            return self.call_target(callee);
        }
        let bytes = (8 * args.len()) as i32;
        match args {
            [] => {}
            [arg] => {
                self.expr(arg)?;
                self.a.push_rax();
            }
            _ => {
                self.a.sub_rsp(bytes);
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
            self.a.add_rsp(bytes);
        }
        Ok(())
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
            Callee::Local(l) => match self.locs[*l] {
                Loc::Reg(r) => self.a.call_reg(r),
                Loc::Slot(d) => {
                    self.a.load(Reg::Rax, d);
                    self.a.call_reg(Reg::Rax);
                }
                Loc::Block(_) => return Err("internal error: call of a block".to_string()),
            },
        }
        Ok(())
    }

    /// Division by zero is a runtime error; `i64::MIN / -1` wraps to `i64::MIN`
    /// and `i64::MIN % -1` is 0.
    fn divide(&mut self, l: &Expr, r: &Expr, remainder: bool, line: u32) -> Res {
        match r {
            Expr::Const(0) => {
                self.expr(l)?;
                let at = self.divide_fault(line);
                self.a.jmp(at);
            }
            Expr::Const(1) => {
                self.expr(l)?;
                if remainder {
                    self.a.xor_eax_eax();
                }
            }
            Expr::Const(-1) => {
                self.expr(l)?;
                if remainder {
                    self.a.xor_eax_eax();
                } else {
                    self.a.neg_rax();
                }
            }
            Expr::Const(c) if *c != i64::MIN => {
                self.expr(l)?;
                self.divide_by_constant(*c, remainder);
            }
            _ => {
                let o = self.eval_pair(l, r)?;
                self.a.mov_opd(Reg::Rcx, o);
                self.checked_divide(remainder, line);
            }
        }
        Ok(())
    }

    fn divide_fault(&mut self, line: u32) -> Label {
        let at = self.a.new_label();
        self.cold.push(ColdPath {
            at,
            line,
            fault: Fault::DivideByZero,
        });
        at
    }

    /// rax = rax / c (or % c) for a constant `c` with |c| >= 2: a high multiply by
    /// a precomputed reciprocal instead of the slow `idiv`.
    fn divide_by_constant(&mut self, c: i64, remainder: bool) {
        let (m, shift) = magic(c);
        self.a.mov_rr(Reg::Rcx, Reg::Rax); // n, kept for the correction and the remainder
        self.a.mov_imm(Reg::Rax, m);
        self.a.imul_wide(Reg::Rcx); // rdx = high 64 bits of m * n
        if c > 0 && m < 0 {
            self.a.alu_opd(Alu::Add, Reg::Rdx, Opd::Reg(Reg::Rcx));
        } else if c < 0 && m > 0 {
            self.a.alu_opd(Alu::Sub, Reg::Rdx, Opd::Reg(Reg::Rcx));
        }
        if shift > 0 {
            self.a.sar_imm(Reg::Rdx, shift as u8);
        }
        self.a.mov_rr(Reg::Rax, Reg::Rdx);
        self.a.shr_imm(Reg::Rax, 63); // +1 for negative quotients: round toward zero
        self.a.alu_opd(Alu::Add, Reg::Rax, Opd::Reg(Reg::Rdx)); // rax = quotient
        if remainder {
            match i32::try_from(c) {
                Ok(small) => self.a.imul_opd(Reg::Rax, Opd::Imm(small)),
                Err(_) => {
                    self.a.mov_imm(Reg::Rdx, c);
                    self.a.imul_opd(Reg::Rax, Opd::Reg(Reg::Rdx));
                }
            }
            self.a.alu_opd(Alu::Sub, Reg::Rcx, Opd::Reg(Reg::Rax));
            self.a.mov_rr(Reg::Rax, Reg::Rcx); // n - quotient * c
        }
    }

    /// rax = lhs, rcx = rhs, with the zero and -1 cases handled at run time.
    fn checked_divide(&mut self, remainder: bool, line: u32) {
        let normal = self.a.new_label();
        let done = self.a.new_label();
        let zero = self.divide_fault(line);
        self.a.test_rcx_rcx();
        self.a.jcc(Cc::E, zero);
        self.a.cmp_rcx_m1();
        self.a.jcc(Cc::Ne, normal);
        if remainder {
            self.a.xor_eax_eax();
        } else {
            self.a.neg_rax();
        }
        self.a.jmp(done);
        self.a.bind(normal);
        self.a.cqo();
        self.a.idiv_rcx();
        if remainder {
            self.a.mov_rax_rdx();
        }
        self.a.bind(done);
    }
}

#[cfg(test)]
mod tests {
    use super::magic;

    /// The exact arithmetic `divide_by_constant` emits, step by step.
    fn quotient(n: i64, d: i64) -> i64 {
        let (m, shift) = magic(d);
        let mut q = ((i128::from(m) * i128::from(n)) >> 64) as i64;
        if d > 0 && m < 0 {
            q = q.wrapping_add(n);
        } else if d < 0 && m > 0 {
            q = q.wrapping_sub(n);
        }
        q >>= shift;
        q.wrapping_add(((q as u64) >> 63) as i64)
    }

    fn remainder(n: i64, d: i64) -> i64 {
        n.wrapping_sub(quotient(n, d).wrapping_mul(d))
    }

    #[test]
    fn multiply_by_reciprocal_equals_hardware_division() {
        let mut divisors: Vec<i64> = (-300..=300).filter(|d: &i64| d.abs() >= 2).collect();
        divisors.extend([
            i64::MAX,
            i64::MIN + 1,
            1 << 31,
            -(1 << 31),
            1 << 32,
            1 << 62,
            -(1 << 62),
            1_000_000_007,
            -1_000_000_007,
            641,
            6_700_417,
            0x7FFF_FFFF,
            0x8000_0001,
        ]);
        let mut dividends: Vec<i64> = vec![
            i64::MIN,
            i64::MIN + 1,
            i64::MAX,
            i64::MAX - 1,
            0,
            1,
            -1,
            1 << 31,
            -(1 << 31),
            1 << 32,
            1 << 62,
            -(1 << 62),
        ];
        dividends.extend(-3000..=3000);
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        for _ in 0..3000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            dividends.push(x as i64);
        }
        for &d in &divisors {
            let mut around_multiples = Vec::new();
            for k in [-3i64, -2, -1, 1, 2, 3, 1000, -1000] {
                for delta in [-1i64, 0, 1] {
                    around_multiples.push(k.wrapping_mul(d).wrapping_add(delta));
                }
            }
            for &n in dividends.iter().chain(&around_multiples) {
                assert_eq!(quotient(n, d), n.wrapping_div(d), "{n} / {d}");
                assert_eq!(remainder(n, d), n.wrapping_rem(d), "{n} % {d}");
            }
        }
    }
}
