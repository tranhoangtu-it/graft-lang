//! The forms of instructions that only a release build uses: any register, any address, and
//! numbers with a point in registers of their own.

use super::{Alu, Asm, Cc, Mem, Reg, Reloc, Shift, Sse, Target};

/// One of the registers `xmm0` to `xmm15`.
pub type Xmm = u8;

/// Where an instruction finds what it reads or writes, when that is not a register.
#[derive(Clone, Debug)]
pub enum Place {
    Mem(Mem),
    /// Something the linker knows the place of.
    Far(Target),
}

/// The second operand of an operation on whole numbers.
#[derive(Clone, Debug)]
pub enum Source {
    Imm(i32),
    Reg(Reg),
    Place(Place),
}

/// The second operand of an operation on numbers with a point.
#[derive(Clone, Debug)]
pub enum Point {
    Xmm(Xmm),
    Place(Place),
}

/// What comes before the opcode of an instruction on numbers with a point.
const DOUBLE: Option<u8> = Some(0xF2);
const PACKED: Option<u8> = Some(0x66);

impl Asm {
    /// An instruction with a register and a place; `prefix` comes before everything else.
    fn with_place(&mut self, prefix: Option<u8>, wide: bool, code: &[u8], reg: u8, at: Place) {
        if let Some(p) = prefix {
            self.raw(&[p]);
        }
        match at {
            Place::Mem(m) => self.mem_op(wide, code, reg, m),
            Place::Far(target) => {
                let rex = (u8::from(wide) << 3) | ((reg >> 3) << 2);
                // The lowest byte of some registers only has a name with this prefix.
                if rex != 0 || (!wide && (4..8).contains(&reg)) {
                    self.raw(&[0x40 | rex]);
                }
                self.raw(code);
                self.raw(&[0x05 | ((reg & 7) << 3)]);
                self.relocs.push(Reloc {
                    at: self.code.len(),
                    target,
                });
                self.imm32(0);
            }
        }
    }

    /// The same with two registers.
    fn with_regs(&mut self, prefix: Option<u8>, wide: bool, code: &[u8], reg: u8, rm: u8) {
        if let Some(p) = prefix {
            self.raw(&[p]);
        }
        let rex = (u8::from(wide) << 3) | ((reg >> 3) << 2) | (rm >> 3);
        if rex != 0 {
            self.raw(&[0x40 | rex]);
        }
        self.raw(code);
        self.modrm_rr(reg, rm);
    }

    // ---- whole numbers ------------------------------------------------------

    /// mov dst, [place]
    pub fn get(&mut self, dst: Reg, at: Place) {
        self.with_place(None, true, &[0x8B], dst as u8, at);
    }

    /// mov [place], src
    pub fn put(&mut self, at: Place, src: Reg) {
        self.with_place(None, true, &[0x89], src as u8, at);
    }

    /// movzx dst, byte [place]
    pub fn get_byte(&mut self, dst: Reg, at: Place) {
        self.with_place(None, false, &[0x0F, 0xB6], dst as u8, at);
    }

    /// mov byte [place], src
    pub fn put_byte(&mut self, at: Place, src: Reg) {
        self.with_place(None, false, &[0x88], src as u8, at);
    }

    /// add / or / and / sub / xor / cmp dst, source
    pub fn alu(&mut self, op: Alu, dst: Reg, src: Source) {
        match src {
            Source::Imm(0) if matches!(op, Alu::Cmp) => self.test(dst, dst),
            Source::Imm(v) => self.alu_opd(op, dst, super::Opd::Imm(v)),
            Source::Reg(r) => self.alu_opd(op, dst, super::Opd::Reg(r)),
            Source::Place(at) => self.with_place(None, true, &[op.r_rm()], dst as u8, at),
        }
    }

    /// cmp [place], src
    pub fn cmp_place(&mut self, at: Place, src: Reg) {
        self.with_place(None, true, &[Alu::Cmp.rm_r()], src as u8, at);
    }

    /// imul dst, source
    pub fn mul(&mut self, dst: Reg, src: Source) {
        match src {
            Source::Imm(v) => self.imul_opd(dst, super::Opd::Imm(v)),
            Source::Reg(r) => self.imul_opd(dst, super::Opd::Reg(r)),
            Source::Place(at) => self.with_place(None, true, &[0x0F, 0xAF], dst as u8, at),
        }
    }

    /// imul dst, src, imm
    pub fn mul_by(&mut self, dst: Reg, src: Reg, by: i32) {
        match i8::try_from(by) {
            Ok(short) => {
                self.with_regs(None, true, &[0x6B], dst as u8, src as u8);
                self.raw(&[short as u8]);
            }
            Err(_) => self.imul_rri(dst, src, by),
        }
    }

    /// test a, b
    pub fn test(&mut self, a: Reg, b: Reg) {
        self.with_regs(None, true, &[0x85], b as u8, a as u8);
    }

    /// test r, imm
    pub fn test_imm(&mut self, r: Reg, v: i32) {
        // The upper half counts only for a number whose sign fills it.
        self.with_regs(None, v < 0, &[0xF7], 0, r as u8);
        self.imm32(v);
    }

    /// neg reg
    pub fn neg(&mut self, r: Reg) {
        self.with_regs(None, true, &[0xF7], 3, r as u8);
    }

    /// not reg
    pub fn not(&mut self, r: Reg) {
        self.with_regs(None, true, &[0xF7], 2, r as u8);
    }

    /// shl / shr / sar reg, n
    pub fn shift(&mut self, op: Shift, r: Reg, n: u8) {
        if n == 1 {
            self.with_regs(None, true, &[0xD1], op as u8, r as u8);
        } else {
            self.with_regs(None, true, &[0xC1], op as u8, r as u8);
            self.raw(&[n]);
        }
    }

    /// shl / shr / sar reg, cl
    pub fn shift_cl(&mut self, op: Shift, r: Reg) {
        self.with_regs(None, true, &[0xD3], op as u8, r as u8);
    }

    /// xor r32, r32
    pub fn clear(&mut self, r: Reg) {
        self.with_regs(None, false, &[0x31], r as u8, r as u8);
    }

    /// setcc al; movzx dst, al
    pub fn flag(&mut self, cc: Cc, dst: Reg) {
        self.raw(&[0x0F, 0x90 + cc as u8, 0xC0]);
        self.with_regs(None, false, &[0x0F, 0xB6], dst as u8, 0);
    }

    /// cmovcc dst, src
    pub fn mov_if(&mut self, cc: Cc, dst: Reg, src: Reg) {
        self.with_regs(None, true, &[0x0F, 0x40 + cc as u8], dst as u8, src as u8);
    }

    /// push reg
    pub fn push(&mut self, r: Reg) {
        let n = r as u8;
        if n >= 8 {
            self.raw(&[0x41]);
        }
        self.raw(&[0x50 + (n & 7)]);
    }

    pub fn ret(&mut self) {
        self.raw(&[0xC3]);
    }

    /// idiv reg, after `cqo`
    pub fn divide_signed(&mut self, r: Reg) {
        self.cqo();
        self.with_regs(None, true, &[0xF7], 7, r as u8);
    }

    // ---- numbers with a point -----------------------------------------------

    /// movsd dst, [place]
    pub fn get_point(&mut self, dst: Xmm, at: Place) {
        self.with_place(DOUBLE, false, &[0x0F, 0x10], dst, at);
    }

    /// movsd [place], src
    pub fn put_point(&mut self, at: Place, src: Xmm) {
        self.with_place(DOUBLE, false, &[0x0F, 0x11], src, at);
    }

    /// movaps dst, src
    pub fn move_point(&mut self, dst: Xmm, src: Xmm) {
        if dst != src {
            self.with_regs(None, false, &[0x0F, 0x28], dst, src);
        }
    }

    /// movq dst, src
    pub fn point_of(&mut self, dst: Xmm, src: Reg) {
        self.with_regs(PACKED, true, &[0x0F, 0x6E], dst, src as u8);
    }

    /// movq dst, src
    pub fn word_of(&mut self, dst: Reg, src: Xmm) {
        self.with_regs(PACKED, true, &[0x0F, 0x7E], src, dst as u8);
    }

    fn point_op(&mut self, prefix: Option<u8>, wide: bool, code: u8, dst: u8, src: Point) {
        match src {
            Point::Xmm(x) => self.with_regs(prefix, wide, &[0x0F, code], dst, x),
            Point::Place(at) => self.with_place(prefix, wide, &[0x0F, code], dst, at),
        }
    }

    /// addsd / subsd / mulsd / divsd dst, source
    pub fn point(&mut self, op: Sse, dst: Xmm, src: Point) {
        self.point_op(DOUBLE, false, op as u8, dst, src);
    }

    /// sqrtsd dst, source
    pub fn root(&mut self, dst: Xmm, src: Point) {
        self.point_op(DOUBLE, false, 0x51, dst, src);
    }

    /// ucomisd a, source
    pub fn compare_points(&mut self, a: Xmm, src: Point) {
        self.point_op(PACKED, false, 0x2E, a, src);
    }

    /// xorps dst, src
    pub fn xor_points(&mut self, dst: Xmm, src: Xmm) {
        self.with_regs(None, false, &[0x0F, 0x57], dst, src);
    }

    /// cvtsi2sd dst, src. The register is cleared first: the instruction keeps its upper half,
    /// so it would wait for whatever wrote it before.
    pub fn point_from(&mut self, dst: Xmm, src: Reg) {
        self.xor_points(dst, dst);
        self.with_regs(DOUBLE, true, &[0x0F, 0x2A], dst, src as u8);
    }

    /// cvttsd2si dst, source
    pub fn whole_from(&mut self, dst: Reg, src: Point) {
        self.point_op(DOUBLE, true, 0x2C, dst as u8, src);
    }

    /// setnp dl; sete al; and al, dl; movzx dst, al: equal, and both are numbers.
    pub fn flag_same_points(&mut self, dst: Reg) {
        self.raw(&[0x0F, 0x9B, 0xC2, 0x0F, 0x94, 0xC0, 0x20, 0xD0]);
        self.with_regs(None, false, &[0x0F, 0xB6], dst as u8, 0);
    }

    /// jp rel32: one of two compared numbers was none.
    pub fn jump_unordered(&mut self, l: super::Label) {
        self.jump_on(0x8A, l);
    }

    /// Like `finish`, with the short form of each jump that does not go far. All fixups are
    /// those of jumps.
    pub fn finish_short(self) -> Result<(Vec<u8>, Vec<Reloc>), String> {
        let targets = self
            .fixups
            .iter()
            .map(|(_, l)| self.labels[l.0].ok_or("internal error: unbound label"))
            .collect::<Result<Vec<usize>, _>>()?;
        let places: Vec<usize> = self.fixups.iter().map(|(at, _)| *at).collect();
        // The bytes a jump gets shorter by: `jmp` has one before its distance, others two.
        let gains: Vec<usize> = places
            .iter()
            .map(|at| if self.code[at - 1] == 0xE9 { 3 } else { 4 })
            .collect();
        let mut is_short = vec![false; places.len()];
        // How much shorter the code is before each jump, and before a place in it.
        let mut before = vec![0usize; places.len() + 1];
        let shift = |before: &[usize], p: usize| before[places.partition_point(|at| *at < p)];
        let mut changed = true;
        while changed {
            changed = false;
            for i in 0..places.len() {
                before[i + 1] = before[i] + if is_short[i] { gains[i] } else { 0 };
            }
            for i in 0..places.len() {
                let from = places[i] + 4 - before[i + 1];
                let to = targets[i] - shift(&before, targets[i]);
                // What is shortened later only brings the two closer.
                if !is_short[i] && i8::try_from(to as i64 - from as i64).is_ok() {
                    (is_short[i], changed) = (true, true);
                }
            }
        }
        let mut code = Vec::with_capacity(self.code.len() - before[places.len()]);
        let mut copied = 0;
        for i in 0..places.len() {
            let far = targets[i] - shift(&before, targets[i]);
            let own = places[i] + 4 - before[i + 1];
            let by = far as i64 - own as i64;
            if is_short[i] {
                let start = places[i] - (gains[i] - 2);
                code.extend_from_slice(&self.code[copied..start]);
                let op = match self.code[places[i] - 1] {
                    0xE9 => 0xEB,
                    condition => condition - 0x10,
                };
                code.extend_from_slice(&[op, by as i8 as u8]);
            } else {
                code.extend_from_slice(&self.code[copied..places[i]]);
                code.extend_from_slice(&(by as i32).to_le_bytes());
            }
            copied = places[i] + 4;
        }
        code.extend_from_slice(&self.code[copied..]);
        let mut relocs = self.relocs;
        for r in &mut relocs {
            r.at -= shift(&before, r.at);
        }
        Ok((code, relocs))
    }
}
