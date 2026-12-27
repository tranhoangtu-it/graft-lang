//! Minimal x86-64 encoder: only the instructions the debug backend emits.
//! Each method documents the instruction it encodes.

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Imp {
    GetStdHandle,
    WriteFile,
    ExitProcess,
    VirtualAlloc,
    VirtualFree,
}

/// Runtime routines emitted by the linker.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Rt {
    Print,
    PrintText,
    Trap,
    /// `map(bytes)`: fresh zeroed pages from the system, or a trap.
    Map,
    /// `unmap(address, bytes)`: gives pages from `map` back.
    Unmap,
    /// `heap()`: address of the writable, zeroed words the heap keeps its state in.
    Heap,
}

#[derive(Clone, Debug)]
pub enum Target {
    Func(String),
    Rt(Rt),
    Imp(Imp),
    /// Offset into read-only data. Each function counts from its own start; the
    /// linker moves it to the right place.
    Data(usize),
    /// Offset into the writable, zero-filled data every program has.
    Bss(usize),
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
    S = 0x8,
    Ns = 0x9,
    /// Unsigned below (carry set).
    B = 0x2,
    /// Unsigned above or equal.
    Ae = 0x3,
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
            Cc::S => Cc::Ns,
            Cc::Ns => Cc::S,
            Cc::B => Cc::Ae,
            Cc::Ae => Cc::B,
        }
    }
}

/// General-purpose registers the backend uses. `Rax`, `Rcx` and `Rdx` are
/// scratch inside expressions; `Rbx` and `R12`-`R15` are callee-saved and
/// hold variables; `Rsi`, `Rdi`, `R8` and `R9` carry call arguments.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reg {
    Rax = 0,
    Rcx = 1,
    Rdx = 2,
    Rbx = 3,
    Rsi = 6,
    Rdi = 7,
    R8 = 8,
    R9 = 9,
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

/// Two-operand ALU instructions that share one encoding scheme.
#[derive(Clone, Copy, Debug)]
pub enum Alu {
    Add,
    Sub,
    Cmp,
}

impl Alu {
    /// Opcode for `op r/m64, r64`.
    fn rm_r(self) -> u8 {
        match self {
            Alu::Add => 0x01,
            Alu::Sub => 0x29,
            Alu::Cmp => 0x39,
        }
    }

    /// Opcode for `op r64, r/m64`.
    fn r_rm(self) -> u8 {
        match self {
            Alu::Add => 0x03,
            Alu::Sub => 0x2B,
            Alu::Cmp => 0x3B,
        }
    }

    /// `/digit` of the immediate forms (0x81 / 0x83).
    fn ext(self) -> u8 {
        match self {
            Alu::Add => 0,
            Alu::Sub => 5,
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

    /// jmp rel32
    pub fn jmp(&mut self, l: Label) {
        self.raw(&[0xE9]);
        self.fixups.push((self.code.len(), l));
        self.imm32(0);
    }

    /// jcc rel32
    pub fn jcc(&mut self, cc: Cc, l: Label) {
        self.raw(&[0x0F, 0x80 + cc as u8]);
        self.fixups.push((self.code.len(), l));
        self.imm32(0);
    }

    fn call_with(&mut self, target: Target) {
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

    /// call qword ptr [rip+disp32] through the import address table
    pub fn call_imp(&mut self, imp: Imp) {
        self.raw(&[0xFF, 0x15]);
        self.relocs.push(Reloc {
            at: self.code.len(),
            target: Target::Imp(imp),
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

    /// mov rax, [rbp+disp32]
    pub fn load_rbp(&mut self, disp: i32) {
        self.raw(&[0x48, 0x8B, 0x85]);
        self.imm32(disp);
    }

    /// mov [rbp+disp32], rax
    pub fn store_rbp(&mut self, disp: i32) {
        self.raw(&[0x48, 0x89, 0x85]);
        self.imm32(disp);
    }

    /// mov rax, imm (sign-extended imm32 when it fits, else imm64)
    pub fn mov_rax_imm(&mut self, v: i64) {
        if let Ok(small) = i32::try_from(v) {
            self.raw(&[0x48, 0xC7, 0xC0]);
            self.imm32(small);
        } else {
            self.raw(&[0x48, 0xB8]);
            self.code.extend_from_slice(&v.to_le_bytes());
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

    pub fn add_rax_rcx(&mut self) {
        self.raw(&[0x48, 0x01, 0xC8]);
    }

    pub fn sub_rax_rcx(&mut self) {
        self.raw(&[0x48, 0x29, 0xC8]);
    }

    pub fn imul_rax_rcx(&mut self) {
        self.raw(&[0x48, 0x0F, 0xAF, 0xC1]);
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

    /// cmp rax, rcx
    pub fn cmp_rax_rcx(&mut self) {
        self.raw(&[0x48, 0x39, 0xC8]);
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
        self.rex_w(dst as u8, 0);
        self.raw(&[0x8D, 0x05 | ((dst as u8 & 7) << 3)]);
        self.relocs.push(Reloc {
            at: self.code.len(),
            target: Target::Bss(offset),
        });
        self.imm32(0);
    }

    /// mov [rax], rcx
    pub fn store_rcx_at_rax(&mut self) {
        self.raw(&[0x48, 0x89, 0x08]);
    }

    /// mov qword [rbp+disp], imm32 (sign-extended)
    pub fn store_imm(&mut self, disp: i32, v: i32) {
        self.rex_w(0, 0);
        self.raw(&[0xC7]);
        self.modrm_rbp(0, disp);
        self.imm32(v);
    }

    /// mov [rdx], rax
    pub fn store_rax_at_rdx(&mut self) {
        self.raw(&[0x48, 0x89, 0x02]);
    }

    /// pop rcx
    pub fn pop_rcx(&mut self) {
        self.raw(&[0x59]);
    }

    /// pop rdx
    pub fn pop_rdx(&mut self) {
        self.raw(&[0x5A]);
    }

    /// mov rax, [rax]: the length word of an array or text object
    pub fn load_len_rax(&mut self) {
        self.raw(&[0x48, 0x8B, 0x00]);
    }

    /// movzx eax, byte [rax]
    pub fn load_byte_rax(&mut self) {
        self.raw(&[0x0F, 0xB6, 0x00]);
    }

    /// mov [rax], cl
    pub fn store_cl_at_rax(&mut self) {
        self.raw(&[0x88, 0x08]);
    }

    /// cmp rax, [rcx]: index against the length word of the object in rcx
    pub fn cmp_rax_len_rcx(&mut self) {
        self.raw(&[0x48, 0x3B, 0x01]);
    }

    /// cmp rdx, [rcx]
    pub fn cmp_rdx_len_rcx(&mut self) {
        self.raw(&[0x48, 0x3B, 0x11]);
    }

    /// mov rax, [rcx+rax*8+8]: element rax of the array object in rcx
    pub fn load_elem(&mut self) {
        self.raw(&[0x48, 0x8B, 0x44, 0xC1, 0x08]);
    }

    /// mov [rcx+rdx*8+8], rax
    pub fn store_elem(&mut self) {
        self.raw(&[0x48, 0x89, 0x44, 0xD1, 0x08]);
    }

    /// movzx eax, byte [rcx+rax+8]: byte rax of the text object in rcx
    pub fn load_byte_elem(&mut self) {
        self.raw(&[0x0F, 0xB6, 0x44, 0x01, 0x08]);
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
