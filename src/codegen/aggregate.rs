//! Code generation for text and array objects: text literals in read-only data,
//! array `let` initialisation, indexed stores, `byte_at`, and the shared trap
//! taken when an index is out of range.

use super::{array_len, slot_disp, Gen, Loc, Res};
use crate::asm::{Alu, Cc, Label, Opd, Reg};
use crate::ast::{Kind, Node};

/// Arrays up to this length are filled with one store per element, longer ones with a loop.
const UNROLLED_FILL_MAX: usize = 8;

impl Gen {
    /// Loads the address of the array or text object named `name` into `dst`.
    pub(super) fn object_address(&mut self, name: &str, dst: Reg) -> Res {
        match self.find(name)? {
            Loc::Arr(disp) => self.a.lea_rbp(dst, disp),
            Loc::Reg(r) => self.a.mov_rr(dst, r),
            Loc::Mem(disp) => self.a.load(dst, disp),
        }
        Ok(())
    }

    pub(super) fn bounds_trap(&mut self) -> Label {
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
    pub(super) fn text_literal(&mut self, text: &str) {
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

    /// Reserves the frame slots of an array declared by a `let`, fills it, and
    /// returns where it lives. The elements are stored in source order.
    pub(super) fn array_object(&mut self, init: &Node) -> Result<Loc, String> {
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
    pub(super) fn assign_index(&mut self, s: &Node) -> Res {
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
    pub(super) fn byte_at(&mut self, text: &Node, index: &Node) -> Res {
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
}
