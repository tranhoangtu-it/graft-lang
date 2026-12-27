//! Backend: AST -> x86-64. Single pass per function, no IR.
//!
//! Conventions: expression values travel in `rax` (bools are 0/1); `rcx` and
//! `rdx` are scratch. Arguments are evaluated left to right into the caller's
//! outgoing area, so parameter `i` is at `[rbp+16+8*i]`; the caller pops them;
//! results come back in `rax`.
//!
//! Variables: the hottest ones (uses weighted by loop depth) live in callee-saved
//! registers `rbx`, `r12`-`r15`, which the runtime stubs never touch; the rest
//! live in `[rbp-8*(slot+1)]`. Used registers are saved in the first frame slots.
//!
//! Arrays and text are objects `{len: i64, elems}` (8 bytes per array element, one
//! byte per text byte). An array lives in the frame of the function that declares
//! it, text in read-only data; both are passed around as the address of the
//! object. Indexing compares the index with `len` as unsigned (so negative
//! indices fail too) and traps on failure.
//!
//! Code shape: operands (literals, variables) are used in place instead of
//! going through a push/pop pair, and comparisons feed conditional jumps
//! directly instead of materialising a 0/1 first.

use std::collections::HashMap;

use crate::asm::{Alu, Asm, Cc, Label, Opd, Reg, Reloc, Rt};
use crate::ast::{Kind, Node};

pub struct FnCode {
    pub name: String,
    pub code: Vec<u8>,
    pub relocs: Vec<Reloc>,
    /// Read-only data this function refers to (text objects), 8-byte aligned pieces.
    pub data: Vec<u8>,
}

/// Registers handed to variables: callee-saved on Windows x64 and untouched by
/// the runtime stubs in `link.rs`.
const VAR_REGS: [Reg; 5] = [Reg::Rbx, Reg::R12, Reg::R13, Reg::R14, Reg::R15];
/// A variable earns a register once its weighted use count reaches this.
const REG_MIN_WEIGHT: u64 = 6;
/// Each enclosing loop multiplies the weight of a use by this, up to `MAX_LOOP_LEVELS` levels.
const LOOP_WEIGHT: u64 = 8;
const MAX_LOOP_LEVELS: u32 = 3;
/// Arrays up to this length are filled with one store per element, longer ones with a loop.
const UNROLLED_FILL_MAX: usize = 8;
const PAGE: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Loc {
    Reg(Reg),
    /// `[rbp+disp]`
    Mem(i32),
    /// An array object in this frame, its length word at `[rbp+disp]`.
    Arr(i32),
}

impl Loc {
    /// The location as an instruction operand; `None` for an array object, which
    /// is not a value but a place whose address is taken.
    fn opd(self) -> Option<Opd> {
        match self {
            Loc::Reg(r) => Some(Opd::Reg(r)),
            Loc::Mem(d) => Some(Opd::Mem(d)),
            Loc::Arr(_) => None,
        }
    }
}

fn slot_disp(slot: usize) -> i32 {
    -(8 * (slot as i32 + 1))
}

fn param_disp(i: usize) -> i32 {
    16 + 8 * i as i32
}

// ---- register planning ----------------------------------------------------

/// Which declarations get registers. Declarations are numbered in source order:
/// parameters first, then every `let`.
struct Plan {
    regs: Vec<Option<Reg>>,
    /// Frame slots taken by `let`s that stay in memory (an array takes its length word too).
    memory_slots: usize,
}

struct Usage {
    scopes: Vec<Vec<(String, usize)>>,
    weights: Vec<u64>,
    /// Frame slots each declaration needs: 1, or `len + 1` for an array.
    sizes: Vec<usize>,
}

/// Frame slots a `let` with this initializer needs.
fn slots_for(init: &Node) -> usize {
    match init.kind {
        Kind::ArrayLit => init.kids.len() + 1,
        Kind::ArrayRepeat => array_len(init) + 1,
        _ => 1,
    }
}

fn array_len(init: &Node) -> usize {
    match init.kind {
        Kind::ArrayRepeat => init.kids[1].val.parse().unwrap_or(0),
        _ => init.kids.len(),
    }
}

impl Usage {
    fn declare(&mut self, name: &str, slots: usize) {
        let id = self.weights.len();
        self.weights.push(0);
        self.sizes.push(slots);
        if let Some(scope) = self.scopes.last_mut() {
            scope.push((name.to_string(), id));
        }
    }

    fn used(&mut self, name: &str, loops: u32) {
        let found = self
            .scopes
            .iter()
            .rev()
            .find_map(|s| s.iter().rev().find(|(n, _)| n == name).map(|(_, id)| *id));
        if let Some(id) = found {
            let w = LOOP_WEIGHT.pow(loops.min(MAX_LOOP_LEVELS));
            self.weights[id] = self.weights[id].saturating_add(w);
        }
    }

    fn block(&mut self, b: &Node, loops: u32) {
        self.scopes.push(Vec::new());
        for s in &b.kids {
            self.stmt(s, loops);
        }
        self.scopes.pop();
    }

    fn stmt(&mut self, s: &Node, loops: u32) {
        match s.kind {
            Kind::Let | Kind::LetMut => {
                self.expr(&s.kids[1], loops);
                self.declare(&s.val, slots_for(&s.kids[1]));
            }
            Kind::Assign => {
                self.expr(&s.kids[0], loops);
                self.used(&s.val, loops);
            }
            Kind::AssignIndex => {
                for k in &s.kids {
                    self.expr(k, loops);
                }
                self.used(&s.val, loops);
            }
            Kind::If => {
                self.expr(&s.kids[0], loops);
                self.block(&s.kids[1], loops);
                match s.kids.get(2) {
                    Some(e) if e.kind == Kind::If => self.stmt(e, loops),
                    Some(e) => self.block(e, loops),
                    None => {}
                }
            }
            Kind::While => {
                self.expr(&s.kids[0], loops + 1);
                self.block(&s.kids[1], loops + 1);
            }
            Kind::Return | Kind::ExprStmt => {
                for k in &s.kids {
                    self.expr(k, loops);
                }
            }
            _ => {}
        }
    }

    fn expr(&mut self, n: &Node, loops: u32) {
        if matches!(n.kind, Kind::Var | Kind::Index) {
            self.used(&n.val, loops);
        }
        for k in &n.kids {
            self.expr(k, loops);
        }
    }
}

fn plan(f: &Node) -> Plan {
    let params = &f.kids[0].kids;
    let mut usage = Usage {
        scopes: vec![Vec::new()],
        weights: Vec::new(),
        sizes: Vec::new(),
    };
    for p in params {
        usage.declare(&p.val, 1);
    }
    usage.block(&f.kids[3], 0);
    let mut order: Vec<usize> = (0..usage.weights.len())
        .filter(|&i| usage.sizes[i] == 1 && usage.weights[i] >= REG_MIN_WEIGHT)
        .collect();
    order.sort_by(|&a, &b| usage.weights[b].cmp(&usage.weights[a]).then(a.cmp(&b)));
    let mut regs = vec![None; usage.weights.len()];
    for (&decl, &reg) in order.iter().zip(VAR_REGS.iter()) {
        regs[decl] = Some(reg);
    }
    let memory_slots = (params.len()..regs.len())
        .filter(|&i| regs[i].is_none())
        .map(|i| usage.sizes[i])
        .sum();
    Plan { regs, memory_slots }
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

struct Gen {
    a: Asm,
    scopes: Vec<Vec<(String, Loc)>>,
    regs: Vec<Option<Reg>>,
    next_decl: usize,
    next_slot: usize,
    epilogue: Label,
    /// Where a failed bounds check lands; created on first use.
    bounds_trap: Option<Label>,
    data: Vec<u8>,
    /// Offset in `data` of each text object already emitted.
    texts: HashMap<String, usize>,
}

type Res = Result<(), String>;

pub fn gen_fn(f: &Node) -> Result<FnCode, String> {
    let Plan { regs, memory_slots } = plan(f);
    let saved: Vec<Reg> = VAR_REGS
        .iter()
        .copied()
        .filter(|r| regs.contains(&Some(*r)))
        .collect();
    let frame_slots = saved.len() + memory_slots;
    let frame_bytes = 8 * frame_slots;
    let mut a = Asm::new();
    let epilogue = a.new_label();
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
    let mut params = Vec::new();
    for (i, p) in f.kids[0].kids.iter().enumerate() {
        let loc = match regs[i] {
            Some(r) => {
                a.load(r, param_disp(i));
                Loc::Reg(r)
            }
            None => Loc::Mem(param_disp(i)),
        };
        params.push((p.val.clone(), loc));
    }
    let mut g = Gen {
        a,
        next_decl: params.len(),
        scopes: vec![params],
        regs,
        next_slot: saved.len(),
        epilogue,
        bounds_trap: None,
        data: Vec::new(),
        texts: HashMap::new(),
    };
    g.function_body(&f.kids[3])?;
    g.a.bind(epilogue);
    for (i, r) in saved.iter().enumerate() {
        g.a.load(*r, slot_disp(i));
    }
    g.a.epilogue();
    if let Some(trap) = g.bounds_trap {
        g.a.bind(trap);
        g.a.call_rt(Rt::Trap);
    }
    let (code, relocs) = g.a.finish()?;
    Ok(FnCode {
        name: f.val.clone(),
        code,
        relocs,
        data: g.data,
    })
}

fn is_comparison(op: &str) -> bool {
    matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=")
}

fn comparison_cc(op: &str) -> Result<Cc, String> {
    Ok(match op {
        "==" => Cc::E,
        "!=" => Cc::Ne,
        "<" => Cc::L,
        "<=" => Cc::Le,
        ">" => Cc::G,
        ">=" => Cc::Ge,
        other => return Err(format!("internal error: unknown comparison `{other}`")),
    })
}

/// Value of a literal (`-` applied to literals folds), with i64 wraparound.
fn const_int(n: &Node) -> Option<i64> {
    match n.kind {
        Kind::Int => n.val.parse::<u64>().ok().map(|v| v as i64),
        Kind::Bool => Some(i64::from(n.val == "true")),
        Kind::Unary if n.val == "-" => const_int(&n.kids[0]).map(i64::wrapping_neg),
        _ => None,
    }
}

impl Gen {
    fn find(&self, name: &str) -> Result<Loc, String> {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.iter().rev().find(|(n, _)| n == name).map(|(_, l)| *l))
            .ok_or_else(|| format!("internal error: unresolved variable `{name}`"))
    }

    /// The node as an instruction operand, if it needs no code to produce.
    fn operand(&self, n: &Node) -> Option<Opd> {
        if let Some(v) = const_int(n) {
            return i32::try_from(v).ok().map(Opd::Imm);
        }
        if n.kind == Kind::Var {
            return self.find(&n.val).ok().and_then(Loc::opd);
        }
        None
    }

    /// Loads the address of the array or text object named `name` into `dst`.
    fn object_address(&mut self, name: &str, dst: Reg) -> Res {
        match self.find(name)? {
            Loc::Arr(disp) => self.a.lea_rbp(dst, disp),
            Loc::Reg(r) => self.a.mov_rr(dst, r),
            Loc::Mem(disp) => self.a.load(dst, disp),
        }
        Ok(())
    }

    fn bounds_trap(&mut self) -> Label {
        match self.bounds_trap {
            Some(l) => l,
            None => {
                let l = self.a.new_label();
                self.bounds_trap = Some(l);
                l
            }
        }
    }

    /// Address of the text object for `text` in rax, emitting it on first use.
    fn text_literal(&mut self, text: &str) {
        let offset = match self.texts.get(text) {
            Some(&o) => o,
            None => {
                let o = self.data.len();
                self.data
                    .extend_from_slice(&(text.len() as u64).to_le_bytes());
                self.data.extend_from_slice(text.as_bytes());
                while !self.data.len().is_multiple_of(8) {
                    self.data.push(0);
                }
                self.texts.insert(text.to_string(), o);
                o
            }
        };
        self.a.lea_data(Reg::Rax, offset);
    }

    /// Reserves the location of the next `let`; the name is bound separately,
    /// after its initializer has been evaluated.
    fn new_loc(&mut self) -> Loc {
        let decl = self.next_decl;
        self.next_decl += 1;
        match self.regs[decl] {
            Some(r) => Loc::Reg(r),
            None => {
                let slot = self.next_slot;
                self.next_slot += 1;
                Loc::Mem(slot_disp(slot))
            }
        }
    }

    fn function_body(&mut self, b: &Node) -> Res {
        self.scopes.push(Vec::new());
        for (i, s) in b.kids.iter().enumerate() {
            if i + 1 == b.kids.len() && s.kind == Kind::Return {
                // The last `return` falls through into the epilogue.
                if let Some(v) = s.kids.first() {
                    self.expr(v)?;
                }
            } else {
                self.stmt(s)?;
            }
        }
        self.scopes.pop();
        Ok(())
    }

    fn block(&mut self, b: &Node) -> Res {
        self.scopes.push(Vec::new());
        for s in &b.kids {
            self.stmt(s)?;
        }
        self.scopes.pop();
        Ok(())
    }

    /// Evaluates `value` into `loc`.
    fn store_value(&mut self, loc: Loc, value: &Node) -> Res {
        match loc {
            Loc::Reg(r) => match self.operand(value) {
                Some(o) => self.a.mov_opd(r, o),
                None => {
                    self.expr(value)?;
                    self.a.mov_rr(r, Reg::Rax);
                }
            },
            Loc::Mem(d) => {
                self.expr(value)?;
                self.a.store(d, Reg::Rax);
            }
            Loc::Arr(_) => return Err("internal error: assignment to an array".to_string()),
        }
        Ok(())
    }

    /// `x = x + e` (also `-`, `*`) on a register variable updates it in place.
    fn accumulate(&mut self, reg: Reg, value: &Node) -> Result<bool, String> {
        if value.kind != Kind::Binary || !matches!(value.val.as_str(), "+" | "-" | "*") {
            return Ok(false);
        }
        let lhs = &value.kids[0];
        if lhs.kind != Kind::Var || self.find(&lhs.val)? != Loc::Reg(reg) {
            return Ok(false);
        }
        let rhs = &value.kids[1];
        let src = match self.operand(rhs) {
            Some(o) => o,
            None => {
                self.expr(rhs)?;
                Opd::Reg(Reg::Rax)
            }
        };
        match value.val.as_str() {
            "+" => self.a.alu_opd(Alu::Add, reg, src),
            "-" => self.a.alu_opd(Alu::Sub, reg, src),
            _ => self.a.imul_opd(reg, src),
        }
        Ok(true)
    }

    fn stmt(&mut self, s: &Node) -> Res {
        match s.kind {
            Kind::Let | Kind::LetMut => {
                let init = &s.kids[1];
                let loc = if matches!(init.kind, Kind::ArrayLit | Kind::ArrayRepeat) {
                    self.array_object(init)?
                } else {
                    let loc = self.new_loc();
                    self.store_value(loc, init)?;
                    loc
                };
                if let Some(scope) = self.scopes.last_mut() {
                    scope.push((s.val.clone(), loc));
                }
            }
            Kind::AssignIndex => self.assign_index(s)?,
            Kind::Assign => {
                let loc = self.find(&s.val)?;
                if let Loc::Reg(r) = loc {
                    if self.accumulate(r, &s.kids[0])? {
                        return Ok(());
                    }
                }
                self.store_value(loc, &s.kids[0])?;
            }
            Kind::If => {
                let else_l = self.a.new_label();
                self.jump_if(&s.kids[0], false, else_l)?;
                self.block(&s.kids[1])?;
                match s.kids.get(2) {
                    Some(e) => {
                        let end_l = self.a.new_label();
                        self.a.jmp(end_l);
                        self.a.bind(else_l);
                        if e.kind == Kind::If {
                            self.stmt(e)?;
                        } else {
                            self.block(e)?;
                        }
                        self.a.bind(end_l);
                    }
                    None => self.a.bind(else_l),
                }
            }
            Kind::While => {
                // Condition at the bottom: one jump per iteration instead of two.
                let body = self.a.new_label();
                let cond = self.a.new_label();
                self.a.jmp(cond);
                self.a.bind(body);
                self.block(&s.kids[1])?;
                self.a.bind(cond);
                self.jump_if(&s.kids[0], true, body)?;
            }
            Kind::Return => {
                if let Some(v) = s.kids.first() {
                    self.expr(v)?;
                }
                let epi = self.epilogue;
                self.a.jmp(epi);
            }
            Kind::ExprStmt => self.expr(&s.kids[0])?,
            other => {
                return Err(format!(
                    "internal error: unexpected statement `{}`",
                    other.name()
                ))
            }
        }
        Ok(())
    }

    /// Jumps to `target` when the condition evaluates to `want`, else falls through.
    fn jump_if(&mut self, c: &Node, want: bool, target: Label) -> Res {
        match (c.kind, c.val.as_str()) {
            (Kind::Bool, v) => {
                if (v == "true") == want {
                    self.a.jmp(target);
                }
            }
            (Kind::Unary, "!") => self.jump_if(&c.kids[0], !want, target)?,
            (Kind::Binary, "&&" | "||") => {
                let is_and = c.val == "&&";
                if is_and == want {
                    // `a && b` wanted true / `a || b` wanted false: the first side can veto.
                    let skip = self.a.new_label();
                    self.jump_if(&c.kids[0], !want, skip)?;
                    self.jump_if(&c.kids[1], want, target)?;
                    self.a.bind(skip);
                } else {
                    // Either side alone decides.
                    self.jump_if(&c.kids[0], want, target)?;
                    self.jump_if(&c.kids[1], want, target)?;
                }
            }
            (Kind::Binary, op) if is_comparison(op) => {
                let cc = self.compare(c)?;
                self.a.jcc(if want { cc } else { cc.negate() }, target);
            }
            _ => {
                self.expr(c)?;
                self.a.test_rax_rax();
                self.a.jcc(if want { Cc::Ne } else { Cc::E }, target);
            }
        }
        Ok(())
    }

    /// Leaves lhs in `rax` and returns where rhs is: an operand, or `rcx` when
    /// it had to be computed. Operands have no side effects, so they are read
    /// after the other side whatever the source order.
    fn eval_pair(&mut self, l: &Node, r: &Node) -> Result<Opd, String> {
        if let Some(ro) = self.operand(r) {
            self.expr(l)?;
            return Ok(ro);
        }
        if let Some(lo) = self.operand(l) {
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

    /// Emits the comparison and returns the condition that means "true".
    fn compare(&mut self, n: &Node) -> Result<Cc, String> {
        let (l, r) = (&n.kids[0], &n.kids[1]);
        match (self.operand(l), self.operand(r)) {
            (Some(Opd::Reg(lr)), Some(ro)) => self.a.alu_opd(Alu::Cmp, lr, ro),
            _ => {
                let o = self.eval_pair(l, r)?;
                self.a.alu_opd(Alu::Cmp, Reg::Rax, o);
            }
        }
        comparison_cc(&n.val)
    }

    fn expr(&mut self, n: &Node) -> Res {
        match n.kind {
            Kind::Int | Kind::Bool => match const_int(n) {
                Some(v) => self.a.mov_imm(Reg::Rax, v),
                None => return Err(format!("internal error: bad literal `{}`", n.val)),
            },
            Kind::Var => match self.find(&n.val)? {
                Loc::Arr(disp) => self.a.lea_rbp(Reg::Rax, disp),
                loc => {
                    if let Some(o) = loc.opd() {
                        self.a.mov_opd(Reg::Rax, o);
                    }
                }
            },
            Kind::Str => self.text_literal(&n.val),
            Kind::Ref => self.object_address(&n.kids[0].val, Reg::Rax)?,
            Kind::Index => {
                self.expr(&n.kids[0])?;
                self.object_address(&n.val, Reg::Rcx)?;
                self.a.cmp_rax_len_rcx();
                let trap = self.bounds_trap();
                self.a.jcc(Cc::Ae, trap);
                self.a.load_elem();
            }
            Kind::Unary => match const_int(n) {
                Some(v) => self.a.mov_imm(Reg::Rax, v),
                None => {
                    self.expr(&n.kids[0])?;
                    if n.val == "-" {
                        self.a.neg_rax();
                    } else {
                        self.a.xor_eax_1();
                    }
                }
            },
            Kind::Binary => self.binary(n)?,
            Kind::Call => self.call(n)?,
            other => {
                return Err(format!(
                    "internal error: unexpected expression `{}`",
                    other.name()
                ))
            }
        }
        Ok(())
    }

    fn call(&mut self, n: &Node) -> Res {
        match n.val.as_str() {
            "len" => {
                self.expr(&n.kids[0])?;
                self.a.load_len_rax();
                return Ok(());
            }
            "byte_at" => return self.byte_at(&n.kids[0], &n.kids[1]),
            _ => {}
        }
        let k = n.kids.len();
        let bytes = (8 * k) as i32;
        match k {
            0 => {}
            1 => {
                self.expr(&n.kids[0])?;
                self.a.push_rax();
            }
            _ => {
                // Left-to-right evaluation into the outgoing area.
                self.a.sub_rsp(bytes);
                for (i, arg) in n.kids.iter().enumerate() {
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
        match n.val.as_str() {
            "print" => self.a.call_rt(Rt::Print),
            "print_text" => self.a.call_rt(Rt::PrintText),
            name => self.a.call_func(name),
        }
        if k > 0 {
            self.a.add_rsp(bytes);
        }
        Ok(())
    }

    /// Reserves the frame slots of an array declared by a `let`, fills it, and
    /// returns where it lives. The elements are stored in source order.
    fn array_object(&mut self, init: &Node) -> Result<Loc, String> {
        let len = array_len(init);
        let base = slot_disp(self.next_slot + len);
        self.next_slot += len + 1;
        self.next_decl += 1;
        self.a.store_imm(base, len as i32);
        let elem = |i: usize| base + 8 + 8 * i as i32;
        if init.kind == Kind::ArrayLit {
            for (i, e) in init.kids.iter().enumerate() {
                match self.operand(e) {
                    Some(Opd::Imm(v)) => self.a.store_imm(elem(i), v),
                    Some(Opd::Reg(r)) => self.a.store(elem(i), r),
                    _ => {
                        self.expr(e)?;
                        self.a.store(elem(i), Reg::Rax);
                    }
                }
            }
        } else {
            match self.operand(&init.kids[0]) {
                Some(o) => self.a.mov_opd(Reg::Rax, o),
                None => self.expr(&init.kids[0])?,
            }
            if len <= UNROLLED_FILL_MAX {
                for i in 0..len {
                    self.a.store(elem(i), Reg::Rax);
                }
            } else {
                let top = self.a.new_label();
                self.a.mov_imm(Reg::Rcx, len as i64);
                self.a.lea_rbp(Reg::Rdx, elem(0));
                self.a.bind(top);
                self.a.store_rax_at_rdx();
                self.a.alu_opd(Alu::Add, Reg::Rdx, Opd::Imm(8));
                self.a.alu_opd(Alu::Sub, Reg::Rcx, Opd::Imm(1));
                self.a.jcc(Cc::Ne, top);
            }
        }
        Ok(Loc::Arr(base))
    }

    /// `name[index] = value;`: the index is evaluated first, then the value, then
    /// the bounds check decides whether the store happens.
    fn assign_index(&mut self, s: &Node) -> Res {
        let (index, value) = (&s.kids[0], &s.kids[1]);
        match self.operand(index) {
            Some(o) => {
                self.expr(value)?;
                self.a.mov_opd(Reg::Rdx, o);
            }
            None => {
                self.expr(index)?;
                self.a.push_rax();
                self.expr(value)?;
                self.a.pop_rdx();
            }
        }
        self.object_address(&s.val, Reg::Rcx)?;
        self.a.cmp_rdx_len_rcx();
        let trap = self.bounds_trap();
        self.a.jcc(Cc::Ae, trap);
        self.a.store_elem();
        Ok(())
    }

    /// `byte_at(text, index)`: the byte as an `i64`, trapping when out of range.
    fn byte_at(&mut self, text: &Node, index: &Node) -> Res {
        match self.operand(index) {
            Some(o) => {
                self.expr(text)?;
                self.a.mov_rr(Reg::Rcx, Reg::Rax);
                self.a.mov_opd(Reg::Rax, o);
            }
            None => {
                self.expr(text)?;
                self.a.push_rax();
                self.expr(index)?;
                self.a.pop_rcx();
            }
        }
        self.a.cmp_rax_len_rcx();
        let trap = self.bounds_trap();
        self.a.jcc(Cc::Ae, trap);
        self.a.load_byte_elem();
        Ok(())
    }

    fn binary(&mut self, n: &Node) -> Res {
        let op = n.val.as_str();
        match op {
            "&&" | "||" => {
                // Short-circuit: the left value is already the result when it decides.
                let end = self.a.new_label();
                self.expr(&n.kids[0])?;
                self.a.test_rax_rax();
                self.a.jcc(if op == "&&" { Cc::E } else { Cc::Ne }, end);
                self.expr(&n.kids[1])?;
                self.a.bind(end);
            }
            "+" | "-" | "*" => {
                let o = self.eval_pair(&n.kids[0], &n.kids[1])?;
                match op {
                    "+" => self.a.alu_opd(Alu::Add, Reg::Rax, o),
                    "-" => self.a.alu_opd(Alu::Sub, Reg::Rax, o),
                    _ => self.a.imul_opd(Reg::Rax, o),
                }
            }
            "/" | "%" => self.divide(n, op == "%")?,
            _ => {
                let cc = self.compare(n)?;
                self.a.setcc_to_rax(cc);
            }
        }
        Ok(())
    }

    /// Division by zero traps (exit code 101); `i64::MIN / -1` wraps to
    /// `i64::MIN` and `i64::MIN % -1` is 0.
    fn divide(&mut self, n: &Node, remainder: bool) -> Res {
        let (l, r) = (&n.kids[0], &n.kids[1]);
        match const_int(r) {
            Some(0) => {
                self.expr(l)?;
                self.a.call_rt(Rt::Trap);
            }
            Some(1) => {
                self.expr(l)?;
                if remainder {
                    self.a.xor_eax_eax();
                }
            }
            Some(-1) => {
                self.expr(l)?;
                if remainder {
                    self.a.xor_eax_eax();
                } else {
                    self.a.neg_rax();
                }
            }
            Some(c) if c != i64::MIN => {
                self.expr(l)?;
                self.divide_by_constant(c, remainder);
            }
            _ => {
                let o = self.eval_pair(l, r)?;
                self.a.mov_opd(Reg::Rcx, o);
                self.checked_divide(remainder);
            }
        }
        Ok(())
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
    fn checked_divide(&mut self, remainder: bool) {
        let nonzero = self.a.new_label();
        let normal = self.a.new_label();
        let done = self.a.new_label();
        self.a.test_rcx_rcx();
        self.a.jcc(Cc::Ne, nonzero);
        self.a.call_rt(Rt::Trap);
        self.a.bind(nonzero);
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
