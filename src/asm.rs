//! Minimal x86-64 encoder: only the instructions the compiler emits.
//! Each method documents the instruction it encodes.

pub mod forms;

/// Runtime routines emitted by the linker.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Rt {
    /// `system(which, a, b, c, d, e, f, g)`: calls the operating system.
    System,
    /// `mul_mod(a, b, m)`: what is left of `a * b`, in 128 bits, after a division by `m`.
    /// `a` and `b` are from 0 to `m - 1`.
    MulMod,
    /// `heap()`: address of the writable, zeroed words the runtime keeps its state in.
    Heap,
    /// The same in a program with threads, each of which has a state of its own, found
    /// through a register of the thread.
    ThreadHeap(crate::link::Os),
    /// `swap(at, new)`: stores a word and gives the one before, as one step for all threads.
    Swap,
    /// `cas(at, old, new)`: stores `new` if `old` is there, and gives what was there.
    Cas,
    /// `fetch_add(at, n)`: adds to a word and gives the one before.
    FetchAdd,
    /// `look(at)`: the word at an address, which another thread may change at any time. It is
    /// read anew each time.
    Look,
    /// `divide(m, low, high)`: the 128 bits of `high` and `low` divided by `m`, without signs.
    /// `high` is less than `m`, so that the quotient is one word.
    Divide,
    /// `pause()`: tells the processor that this waits for another thread.
    Pause,
}

#[derive(Clone, Debug)]
pub enum Target {
    Func(String),
    Rt(Rt),
    /// The table of imported functions, on targets that have one.
    Imports,
    /// Offset into read-only data. Each function counts from its own start; the
    /// linker moves it to the right place.
    Data(usize),
    /// Offset into the writable, zero-filled data every program has.
    Bss(usize),
    /// What a table is the address of, by its symbol.
    Table(String),
    /// The word that holds the address of a function, by its symbol.
    Value(String),
    /// The start of the image in memory.
    Image,
    /// The path of the area that a program shares with the compiler, see `hot.rs`.
    HotPath,
    /// The code that says where a loop of this function goes on, by its number.
    Door(usize),
    /// The words that say where the image holds addresses, on targets that write
    /// them when the program starts.
    Addresses,
}

/// A 32-bit field at `at` that the linker fills in (rel32 or RIP-relative disp32).
#[derive(Clone, Debug)]
pub struct Reloc {
    pub at: usize,
    pub target: Target,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Label(usize);

#[derive(Clone, Copy, Debug)]
pub enum Cc {
    E = 0x4,
    Ne = 0x5,
    L = 0xC,
    Ge = 0xD,
    Le = 0xE,
    G = 0xF,
    /// Unsigned below (carry set).
    B = 0x2,
    /// Unsigned above or equal.
    Ae = 0x3,
    /// Unsigned below or equal, or unordered after a float comparison.
    Be = 0x6,
    /// Unsigned above.
    A = 0x7,
}

impl Cc {
    /// The condition that holds exactly when `self` does not.
    pub fn negate(self) -> Cc {
        match self {
            Cc::E => Cc::Ne,
            Cc::Ne => Cc::E,
            Cc::L => Cc::Ge,
            Cc::Ge => Cc::L,
            Cc::Le => Cc::G,
            Cc::G => Cc::Le,
            Cc::B => Cc::Ae,
            Cc::Ae => Cc::B,
            Cc::Be => Cc::A,
            Cc::A => Cc::Be,
        }
    }
}

/// General-purpose registers the backend uses. `Rax`, `Rcx` and `Rdx` are
/// scratch inside expressions; `Rbx` and `R12`-`R15` are callee-saved and
/// hold variables; `Rsi`, `Rdi`, `R8` and `R9` carry call arguments, and `R10` what a
/// lambda finds its variables by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reg {
    Rax = 0,
    Rcx = 1,
    Rdx = 2,
    Rbx = 3,
    /// Only ever the base of an address, in a release build.
    Rsp = 4,
    /// The frame pointer; a release build has none and keeps variables in it.
    Rbp = 5,
    Rsi = 6,
    Rdi = 7,
    R8 = 8,
    R9 = 9,
    /// Holds the function value while it is called.
    R10 = 10,
    /// Only between the code of a door and the call that follows it.
    R11 = 11,
    R12 = 12,
    R13 = 13,
    R14 = 14,
    R15 = 15,
}

/// Source operand of an instruction: immediate, register, or `[rbp+disp]`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opd {
    Imm(i32),
    Reg(Reg),
    Mem(i32),
}

/// A place in memory: `[base + index * scale + disp]`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mem {
    pub base: Reg,
    /// The index register and its scale: 1, 2, 4 or 8. Never `Rsp`.
    pub index: Option<(Reg, u8)>,
    pub disp: i32,
}

impl Mem {
    pub fn at(base: Reg, disp: i32) -> Mem {
        Mem {
            base,
            index: None,
            disp,
        }
    }
}

/// Two-operand ALU instructions that share one encoding scheme.
#[derive(Clone, Copy, Debug)]
pub enum Alu {
    Add,
    Or,
    And,
    Sub,
    Xor,
    Cmp,
}

/// Shift instructions, by the `/digit` of their encoding.
#[derive(Clone, Copy, Debug)]
pub enum Shift {
    Left = 4,
    /// Fills with zeros.
    Right = 5,
    /// Copies the sign.
    RightSigned = 7,
}

/// Scalar double instructions `op xmm0, xmm1`, by opcode.
#[derive(Clone, Copy, Debug)]
pub enum Sse {
    Add = 0x58,
    Mul = 0x59,
    Sub = 0x5C,
    Div = 0x5E,
}

impl Alu {
    /// Opcode for `op r/m64, r64`.
    fn rm_r(self) -> u8 {
        match self {
            Alu::Add => 0x01,
            Alu::Or => 0x09,
            Alu::And => 0x21,
            Alu::Sub => 0x29,
            Alu::Xor => 0x31,
            Alu::Cmp => 0x39,
        }
    }

    /// Opcode for `op r64, r/m64`.
    fn r_rm(self) -> u8 {
        match self {
            Alu::Add => 0x03,
            Alu::Or => 0x0B,
            Alu::And => 0x23,
            Alu::Sub => 0x2B,
            Alu::Xor => 0x33,
            Alu::Cmp => 0x3B,
        }
    }

    /// `/digit` of the immediate forms (0x81 / 0x83).
    fn ext(self) -> u8 {
        match self {
            Alu::Add => 0,
            Alu::Or => 1,
            Alu::And => 4,
            Alu::Sub => 5,
            Alu::Xor => 6,
            Alu::Cmp => 7,
        }
    }
}

#[derive(Default)]
pub struct Asm {
    pub code: Vec<u8>,
    labels: Vec<Option<usize>>,
    fixups: Vec<(usize, Label)>,
    relocs: Vec<Reloc>,
}

impl Asm {
    pub fn new() -> Asm {
        Asm::default()
    }

    pub fn raw(&mut self, bytes: &[u8]) {
        self.code.extend_from_slice(bytes);
    }

    fn imm32(&mut self, v: i32) {
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    pub fn new_label(&mut self) -> Label {
        self.labels.push(None);
        Label(self.labels.len() - 1)
    }

    pub fn bind(&mut self, l: Label) {
        self.labels[l.0] = Some(self.code.len());
    }

    /// Where a label is, once it is bound.
    pub fn position(&self, l: Label) -> Option<usize> {
        self.labels[l.0]
    }

    /// lea dst, [rip+disp32] to a label
    pub fn lea_label(&mut self, dst: Reg, l: Label) {
        self.rex_w(dst as u8, 0);
        self.raw(&[0x8D, 0x05 | ((dst as u8 & 7) << 3)]);
        self.fixups.push((self.code.len(), l));
        self.imm32(0);
    }

    /// call [r10]
    pub fn call_at_r10(&mut self) {
        self.raw(&[0x41, 0xFF, 0x12]);
    }

    /// jmp rel32
    pub fn jmp(&mut self, l: Label) {
        self.raw(&[0xE9]);
        self.fixups.push((self.code.len(), l));
        self.imm32(0);
    }

    /// jcc rel32
    pub fn jcc(&mut self, cc: Cc, l: Label) {
        self.jump_on(0x80 + cc as u8, l);
    }

    fn jump_on(&mut self, code: u8, l: Label) {
        self.raw(&[0x0F, code]);
        self.fixups.push((self.code.len(), l));
        self.imm32(0);
    }

    pub(crate) fn call_with(&mut self, target: Target) {
        self.raw(&[0xE8]);
        self.relocs.push(Reloc {
            at: self.code.len(),
            target,
        });
        self.imm32(0);
    }

    /// call rel32 to a user function
    pub fn call_func(&mut self, name: &str) {
        self.call_with(Target::Func(name.to_string()));
    }

    /// call rel32 to a runtime routine
    pub fn call_rt(&mut self, rt: Rt) {
        self.call_with(Target::Rt(rt));
    }

    /// lea r11, [rip+disp32]: the address of the import table
    pub fn lea_r11_imports(&mut self) {
        self.raw(&[0x4C, 0x8D, 0x1D]);
        self.relocs.push(Reloc {
            at: self.code.len(),
            target: Target::Imports,
        });
        self.imm32(0);
    }

    /// push rbp; mov rbp, rsp
    pub fn prologue(&mut self) {
        self.raw(&[0x55, 0x48, 0x89, 0xE5]);
    }

    /// mov rsp, rbp; pop rbp; ret
    pub fn epilogue(&mut self) {
        self.raw(&[0x48, 0x89, 0xEC, 0x5D, 0xC3]);
    }

    /// sub rsp, imm (the short form when it fits a signed byte)
    pub fn sub_rsp(&mut self, n: i32) {
        self.rsp_adjust(0xEC, n);
    }

    /// add rsp, imm (the short form when it fits a signed byte)
    pub fn add_rsp(&mut self, n: i32) {
        self.rsp_adjust(0xC4, n);
    }

    fn rsp_adjust(&mut self, modrm: u8, n: i32) {
        match i8::try_from(n) {
            Ok(n8) => self.raw(&[0x48, 0x83, modrm, n8 as u8]),
            Err(_) => {
                self.raw(&[0x48, 0x81, modrm]);
                self.imm32(n);
            }
        }
    }

    pub fn push_rax(&mut self) {
        self.raw(&[0x50]);
    }

    pub fn pop_rax(&mut self) {
        self.raw(&[0x58]);
    }

    /// pop reg
    pub fn pop_reg(&mut self, r: Reg) {
        let n = r as u8;
        if n >= 8 {
            self.raw(&[0x41]);
        }
        self.raw(&[0x58 + (n & 7)]);
    }

    pub fn mov_rcx_rax(&mut self) {
        self.raw(&[0x48, 0x89, 0xC1]);
    }

    pub fn mov_rax_rdx(&mut self) {
        self.raw(&[0x48, 0x89, 0xD0]);
    }

    pub fn neg_rax(&mut self) {
        self.raw(&[0x48, 0xF7, 0xD8]);
    }

    /// xor eax, 1 (boolean not; clears the upper half of rax)
    pub fn xor_eax_1(&mut self) {
        self.raw(&[0x83, 0xF0, 0x01]);
    }

    pub fn xor_eax_eax(&mut self) {
        self.raw(&[0x31, 0xC0]);
    }

    pub fn test_rax_rax(&mut self) {
        self.raw(&[0x48, 0x85, 0xC0]);
    }

    pub fn test_rcx_rcx(&mut self) {
        self.raw(&[0x48, 0x85, 0xC9]);
    }

    /// cmp rcx, -1
    pub fn cmp_rcx_m1(&mut self) {
        self.raw(&[0x48, 0x83, 0xF9, 0xFF]);
    }

    pub fn cqo(&mut self) {
        self.raw(&[0x48, 0x99]);
    }

    pub fn idiv_rcx(&mut self) {
        self.raw(&[0x48, 0xF7, 0xF9]);
    }

    /// xor edx, edx; div rcx
    pub fn div_rcx(&mut self) {
        self.raw(&[0x31, 0xD2, 0x48, 0xF7, 0xF1]);
    }

    /// setcc al; movzx eax, al
    pub fn setcc_to_rax(&mut self, cc: Cc) {
        self.raw(&[0x0F, 0x90 + cc as u8, 0xC0, 0x0F, 0xB6, 0xC0]);
    }

    // ---- register-allocating backend ------------------------------------

    /// REX.W prefix; `reg` and `rm` are the register numbers in ModRM.reg / ModRM.rm.
    fn rex_w(&mut self, reg: u8, rm: u8) {
        self.raw(&[0x48 | ((reg >> 3) << 2) | (rm >> 3)]);
    }

    fn modrm_rr(&mut self, reg: u8, rm: u8) {
        self.raw(&[0xC0 | ((reg & 7) << 3) | (rm & 7)]);
    }

    /// ModRM (+ displacement) for `[rbp+disp]`, using the short form when it fits.
    fn modrm_rbp(&mut self, reg: u8, disp: i32) {
        match i8::try_from(disp) {
            Ok(d8) => self.raw(&[0x45 | ((reg & 7) << 3), d8 as u8]),
            Err(_) => {
                self.raw(&[0x85 | ((reg & 7) << 3)]);
                self.imm32(disp);
            }
        }
    }

    /// ModRM + SIB (+ displacement) for `[rsp+disp]`.
    fn modrm_rsp(&mut self, reg: u8, disp: i32) {
        match i8::try_from(disp) {
            Ok(d8) => self.raw(&[0x44 | ((reg & 7) << 3), 0x24, d8 as u8]),
            Err(_) => {
                self.raw(&[0x84 | ((reg & 7) << 3), 0x24]);
                self.imm32(disp);
            }
        }
    }

    /// lea dst, [rbp+disp]
    pub fn lea_rbp(&mut self, dst: Reg, disp: i32) {
        self.rex_w(dst as u8, 0);
        self.raw(&[0x8D]);
        self.modrm_rbp(dst as u8, disp);
    }

    /// lea dst, [rip+disp32] to read-only data; the linker fills the displacement.
    pub fn lea_data(&mut self, dst: Reg, offset: usize) {
        self.rex_w(dst as u8, 0);
        self.raw(&[0x8D, 0x05 | ((dst as u8 & 7) << 3)]);
        self.relocs.push(Reloc {
            at: self.code.len(),
            target: Target::Data(offset),
        });
        self.imm32(0);
    }

    /// lea dst, [rip+bss+offset]
    pub fn lea_bss(&mut self, dst: Reg, offset: usize) {
        self.lea_target(dst, Target::Bss(offset));
    }

    /// lea dst, [rip+disp32] to something the linker knows the place of
    pub fn lea_target(&mut self, dst: Reg, target: Target) {
        self.rex_w(dst as u8, 0);
        self.raw(&[0x8D, 0x05 | ((dst as u8 & 7) << 3)]);
        self.relocs.push(Reloc {
            at: self.code.len(),
            target,
        });
        self.imm32(0);
    }

    /// mov [rdx], rax
    pub fn store_rax_at_rdx(&mut self) {
        self.raw(&[0x48, 0x89, 0x02]);
    }

    /// pop rdx
    pub fn pop_rdx(&mut self) {
        self.raw(&[0x5A]);
    }

    /// test [rsp+disp32], eax: touches a stack page so Windows commits it in order
    pub fn probe_rsp(&mut self, disp: i32) {
        self.raw(&[0x85, 0x84, 0x24]);
        self.imm32(disp);
    }

    /// mov dst, src
    pub fn mov_rr(&mut self, dst: Reg, src: Reg) {
        self.rex_w(src as u8, dst as u8);
        self.raw(&[0x89]);
        self.modrm_rr(src as u8, dst as u8);
    }

    /// mov dst, [rbp+disp]
    pub fn load(&mut self, dst: Reg, disp: i32) {
        self.rex_w(dst as u8, 0);
        self.raw(&[0x8B]);
        self.modrm_rbp(dst as u8, disp);
    }

    /// mov [rbp+disp], src
    pub fn store(&mut self, disp: i32, src: Reg) {
        self.rex_w(src as u8, 0);
        self.raw(&[0x89]);
        self.modrm_rbp(src as u8, disp);
    }

    /// mov [rsp+disp], src
    pub fn store_rsp(&mut self, disp: i32, src: Reg) {
        self.rex_w(src as u8, 0);
        self.raw(&[0x89]);
        self.modrm_rsp(src as u8, disp);
    }

    /// mov qword [rsp+disp], imm32 (sign-extended)
    pub fn store_rsp_imm(&mut self, disp: i32, v: i32) {
        self.rex_w(0, 0);
        self.raw(&[0xC7]);
        self.modrm_rsp(0, disp);
        self.imm32(v);
    }

    /// mov dst, imm: the shortest of mov r32 (zero-extends), mov r64 simm32, movabs.
    pub fn mov_imm(&mut self, dst: Reg, v: i64) {
        let d = dst as u8;
        if (0..=i64::from(u32::MAX)).contains(&v) {
            if d >= 8 {
                self.raw(&[0x41]);
            }
            self.raw(&[0xB8 + (d & 7)]);
            self.imm32(v as u32 as i32);
        } else if let Ok(small) = i32::try_from(v) {
            self.rex_w(0, d);
            self.raw(&[0xC7]);
            self.modrm_rr(0, d);
            self.imm32(small);
        } else {
            self.rex_w(0, d);
            self.raw(&[0xB8 + (d & 7)]);
            self.code.extend_from_slice(&v.to_le_bytes());
        }
    }

    /// mov dst, operand (no instruction when it is already there)
    pub fn mov_opd(&mut self, dst: Reg, src: Opd) {
        match src {
            Opd::Imm(v) => self.mov_imm(dst, i64::from(v)),
            Opd::Reg(r) if r == dst => {}
            Opd::Reg(r) => self.mov_rr(dst, r),
            Opd::Mem(d) => self.load(dst, d),
        }
    }

    /// add / sub / cmp dst, operand
    pub fn alu_opd(&mut self, op: Alu, dst: Reg, src: Opd) {
        let d = dst as u8;
        match src {
            Opd::Imm(v) => {
                self.rex_w(0, d);
                match i8::try_from(v) {
                    Ok(v8) => {
                        self.raw(&[0x83]);
                        self.modrm_rr(op.ext(), d);
                        self.raw(&[v8 as u8]);
                    }
                    Err(_) => {
                        self.raw(&[0x81]);
                        self.modrm_rr(op.ext(), d);
                        self.imm32(v);
                    }
                }
            }
            Opd::Reg(r) => {
                self.rex_w(r as u8, d);
                self.raw(&[op.rm_r()]);
                self.modrm_rr(r as u8, d);
            }
            Opd::Mem(disp) => {
                self.rex_w(d, 0);
                self.raw(&[op.r_rm()]);
                self.modrm_rbp(d, disp);
            }
        }
    }

    /// imul dst, operand
    pub fn imul_opd(&mut self, dst: Reg, src: Opd) {
        let d = dst as u8;
        match src {
            Opd::Imm(v) => {
                self.rex_w(d, d);
                match i8::try_from(v) {
                    Ok(v8) => {
                        self.raw(&[0x6B]);
                        self.modrm_rr(d, d);
                        self.raw(&[v8 as u8]);
                    }
                    Err(_) => {
                        self.raw(&[0x69]);
                        self.modrm_rr(d, d);
                        self.imm32(v);
                    }
                }
            }
            Opd::Reg(r) => {
                self.rex_w(d, r as u8);
                self.raw(&[0x0F, 0xAF]);
                self.modrm_rr(d, r as u8);
            }
            Opd::Mem(disp) => {
                self.rex_w(d, 0);
                self.raw(&[0x0F, 0xAF]);
                self.modrm_rbp(d, disp);
            }
        }
    }

    /// imul src (one operand): rdx:rax = rax * src, signed
    pub fn imul_wide(&mut self, src: Reg) {
        self.rex_w(0, src as u8);
        self.raw(&[0xF7]);
        self.modrm_rr(5, src as u8);
    }

    /// mul src: rdx:rax = rax * src, without signs
    pub fn mul_wide(&mut self, src: Reg) {
        self.rex_w(0, src as u8);
        self.raw(&[0xF7]);
        self.modrm_rr(4, src as u8);
    }

    /// div src: rax = rdx:rax / src, without signs
    pub fn div_wide(&mut self, src: Reg) {
        self.rex_w(0, src as u8);
        self.raw(&[0xF7]);
        self.modrm_rr(6, src as u8);
    }

    /// sar dst, n
    pub fn sar_imm(&mut self, dst: Reg, n: u8) {
        self.rex_w(0, dst as u8);
        self.raw(&[0xC1]);
        self.modrm_rr(7, dst as u8);
        self.raw(&[n]);
    }

    /// shr dst, n
    pub fn shr_imm(&mut self, dst: Reg, n: u8) {
        self.rex_w(0, dst as u8);
        self.raw(&[0xC1]);
        self.modrm_rr(5, dst as u8);
        self.raw(&[n]);
    }

    // ---- general addresses ------------------------------------------------

    /// REX + opcode + ModRM (+ SIB + displacement) for `op reg, [mem]` or
    /// `op [mem], reg`; `wide` selects 64-bit operands.
    fn mem_op(&mut self, wide: bool, opcode: &[u8], reg: u8, m: Mem) {
        let base = m.base as u8;
        let index = m.index.map_or(0, |(r, _)| r as u8);
        let rex = (u8::from(wide) << 3) | ((reg >> 3) << 2) | ((index >> 3) << 1) | (base >> 3);
        // A byte store from sil or dil needs a REX prefix even when it is empty.
        if rex != 0 || (!wide && (4..8).contains(&reg)) {
            self.raw(&[0x40 | rex]);
        }
        self.raw(opcode);
        let short = i8::try_from(m.disp).ok();
        let mode = match short {
            // rbp and r13 as a base always carry a displacement.
            Some(0) if base & 7 != 5 => 0x00,
            Some(_) => 0x40,
            None => 0x80,
        };
        let sib = m.index.is_some() || base & 7 == 4;
        let rm = if sib { 4 } else { base & 7 };
        self.raw(&[mode | ((reg & 7) << 3) | rm]);
        if sib {
            let (index, scale) = m.index.map_or((4, 0), |(r, s)| {
                ((r as u8) & 7, (s.trailing_zeros() as u8) << 6)
            });
            self.raw(&[scale | (index << 3) | (base & 7)]);
        }
        match (mode, short) {
            (0x40, Some(d)) => self.raw(&[d as u8]),
            (0x80, _) => self.imm32(m.disp),
            _ => {}
        }
    }

    /// mov dst, [mem]
    pub fn load_mem(&mut self, dst: Reg, m: Mem) {
        self.mem_op(true, &[0x8B], dst as u8, m);
    }

    /// mov [mem], src
    pub fn store_mem(&mut self, m: Mem, src: Reg) {
        self.mem_op(true, &[0x89], src as u8, m);
    }

    /// mov qword [mem], imm32 (sign-extended)
    pub fn store_mem_imm(&mut self, m: Mem, v: i32) {
        self.mem_op(true, &[0xC7], 0, m);
        self.imm32(v);
    }

    /// movzx dst, byte [mem]
    pub fn load_byte_mem(&mut self, dst: Reg, m: Mem) {
        self.mem_op(false, &[0x0F, 0xB6], dst as u8, m);
    }

    /// mov byte [mem], src
    pub fn store_byte_mem(&mut self, m: Mem, src: Reg) {
        self.mem_op(false, &[0x88], src as u8, m);
    }

    /// lea dst, [mem]
    pub fn lea_mem(&mut self, dst: Reg, m: Mem) {
        self.mem_op(true, &[0x8D], dst as u8, m);
    }

    /// cmp reg, [mem]
    pub fn cmp_mem(&mut self, reg: Reg, m: Mem) {
        self.mem_op(true, &[0x3B], reg as u8, m);
    }

    /// cmp qword [mem], imm (sign-extended)
    pub fn cmp_mem_imm(&mut self, m: Mem, v: i32) {
        match i8::try_from(v) {
            Ok(v8) => {
                self.mem_op(true, &[0x83], 7, m);
                self.raw(&[v8 as u8]);
            }
            Err(_) => {
                self.mem_op(true, &[0x81], 7, m);
                self.imm32(v);
            }
        }
    }

    /// imul dst, src, imm32
    pub fn imul_rri(&mut self, dst: Reg, src: Reg, v: i32) {
        self.rex_w(dst as u8, src as u8);
        self.raw(&[0x69]);
        self.modrm_rr(dst as u8, src as u8);
        self.imm32(v);
    }

    // ---- bits and floats --------------------------------------------------

    /// not rax
    pub fn not_rax(&mut self) {
        self.raw(&[0x48, 0xF7, 0xD0]);
    }

    /// shl / shr / sar rax, n
    pub fn shift_rax_imm(&mut self, op: Shift, n: u8) {
        self.raw(&[0x48, 0xC1, 0xC0 | ((op as u8) << 3), n]);
    }

    /// shl / shr / sar rax, cl
    pub fn shift_rax_cl(&mut self, op: Shift) {
        self.raw(&[0x48, 0xD3, 0xC0 | ((op as u8) << 3)]);
    }

    /// movq xmm0, rax
    pub fn xmm0_from_rax(&mut self) {
        self.raw(&[0x66, 0x48, 0x0F, 0x6E, 0xC0]);
    }

    /// movq xmm1, rcx
    pub fn xmm1_from_rcx(&mut self) {
        self.raw(&[0x66, 0x48, 0x0F, 0x6E, 0xC9]);
    }

    /// movq rax, xmm0
    pub fn rax_from_xmm0(&mut self) {
        self.raw(&[0x66, 0x48, 0x0F, 0x7E, 0xC0]);
    }

    /// addsd / subsd / mulsd / divsd xmm0, xmm1
    pub fn sse(&mut self, op: Sse) {
        self.raw(&[0xF2, 0x0F, op as u8, 0xC1]);
    }

    /// ucomisd xmm0, xmm1
    pub fn compare_xmm0_xmm1(&mut self) {
        self.raw(&[0x66, 0x0F, 0x2E, 0xC1]);
    }

    /// ucomisd xmm1, xmm0
    pub fn compare_xmm1_xmm0(&mut self) {
        self.raw(&[0x66, 0x0F, 0x2E, 0xC8]);
    }

    /// setnp al; sete cl; and al, cl; movzx eax, al: equal and not unordered.
    pub fn float_equal_to_rax(&mut self) {
        self.raw(&[0x0F, 0x9B, 0xC0, 0x0F, 0x94, 0xC1]);
        self.raw(&[0x20, 0xC8, 0x0F, 0xB6, 0xC0]);
    }

    /// cvtsi2sd xmm0, rax
    pub fn float_from_int(&mut self) {
        self.raw(&[0xF2, 0x48, 0x0F, 0x2A, 0xC0]);
    }

    /// cvttsd2si rax, xmm0
    pub fn int_from_float(&mut self) {
        self.raw(&[0xF2, 0x48, 0x0F, 0x2C, 0xC0]);
    }

    /// sqrtsd xmm0, xmm0
    pub fn sqrt_xmm0(&mut self) {
        self.raw(&[0xF2, 0x0F, 0x51, 0xC0]);
    }

    /// btc rax, 63: flips the sign bit
    pub fn flip_sign_rax(&mut self) {
        self.raw(&[0x48, 0x0F, 0xBA, 0xF8, 63]);
    }

    /// call reg
    pub fn call_reg(&mut self, r: Reg) {
        let n = r as u8;
        if n >= 8 {
            self.raw(&[0x41]);
        }
        self.raw(&[0xFF, 0xD0 | (n & 7)]);
    }

    /// lea dst, [rip+disp32] to a function; the linker fills the displacement.
    pub fn lea_func(&mut self, dst: Reg, name: &str) {
        self.rex_w(dst as u8, 0);
        self.raw(&[0x8D, 0x05 | ((dst as u8 & 7) << 3)]);
        self.relocs.push(Reloc {
            at: self.code.len(),
            target: Target::Func(name.to_string()),
        });
        self.imm32(0);
    }

    /// The word the thread register of the system leads to: the address of the state of the
    /// thread.
    pub fn load_thread_state(&mut self, dst: Reg, os: crate::link::Os) {
        // mov dst, gs:[..] or fs:[..]
        let (register, at) = match os {
            crate::link::Os::Windows => (0x65, crate::pe::THREAD_STATE),
            crate::link::Os::Linux => (0x64, crate::elf::THREAD_STATE),
        };
        let to = dst as u8;
        self.raw(&[
            register,
            0x48 | (to >> 3) << 2,
            0x8B,
            0x04 | (to & 7) << 3,
            0x25,
        ]);
        self.raw(&at.to_le_bytes());
    }

    /// A routine of a few instructions that is no call: `rax` works out the answer, with the
    /// address in `at` and, for `cas`, the new word in `new`. What is added, stored or
    /// expected is in `rax` before.
    pub fn in_place(&mut self, rt: Rt, at: Reg, new: Reg) {
        let at = Mem::at(at, 0);
        match rt {
            Rt::Look => self.mem_op(true, &[0x8B], Reg::Rax as u8, at),
            Rt::Swap => self.mem_op(true, &[0x87], Reg::Rax as u8, at), // xchg
            Rt::Cas => {
                self.raw(&[0xF0]); // lock cmpxchg
                self.mem_op(true, &[0x0F, 0xB1], new as u8, at);
            }
            Rt::FetchAdd => {
                self.raw(&[0xF0]); // lock xadd
                self.mem_op(true, &[0x0F, 0xC1], Reg::Rax as u8, at);
            }
            _ => self.raw(&[0xF3, 0x90]), // pause
        }
    }

    /// Resolves label jumps; returns the code and the relocations left for the linker.
    pub fn finish(self) -> Result<(Vec<u8>, Vec<Reloc>), String> {
        let Asm {
            mut code,
            labels,
            fixups,
            relocs,
        } = self;
        for (pos, label) in fixups {
            let target =
                labels[label.0].ok_or_else(|| "internal error: unbound label".to_string())?;
            let rel = (target as i64 - (pos as i64 + 4)) as i32;
            code[pos..pos + 4].copy_from_slice(&rel.to_le_bytes());
        }
        Ok((code, relocs))
    }
}
