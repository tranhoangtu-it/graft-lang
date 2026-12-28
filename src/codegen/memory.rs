//! Addresses, loads and stores: elements of arrays and vecs with their bounds
//! check, bytes of text, frame blocks, and text literals in read-only data.

use super::{ColdPath, Fault, Gen, Loc, Res};
use crate::asm::{Alu, Cc, Mem, Opd, Reg};
use crate::ir::{Expr, Local};

/// Blocks up to this many elements are filled with one store each, longer ones with a loop.
const UNROLLED_FILL_MAX: usize = 8;

impl Mem {
    pub(super) fn plus(self, offset: i32) -> Mem {
        Mem {
            disp: self.disp + offset,
            ..self
        }
    }
}

impl Gen<'_> {
    fn block_disp(&self, local: Local) -> Result<i32, String> {
        match self.locs[local] {
            Loc::Block(d) => Ok(d),
            _ => Err("internal error: address of a word local".to_string()),
        }
    }

    /// The address as a memory operand, when working it out needs no code or just
    /// a load into `rcx`. That can wait until other values have been computed.
    fn simple_address(&mut self, e: &Expr) -> Result<Option<Mem>, String> {
        Ok(match e {
            Expr::Addr(l, offset) => Some(Mem::at(Reg::Rbp, self.block_disp(*l)? + offset)),
            Expr::Get(l) => Some(match self.locs[*l] {
                Loc::Reg(r) => Mem::at(r, 0),
                Loc::Slot(d) => {
                    self.a.load(Reg::Rcx, d);
                    Mem::at(Reg::Rcx, 0)
                }
                Loc::Block(_) => return Err("internal error: value of a block".to_string()),
            }),
            _ => None,
        })
    }

    fn is_simple_address(e: &Expr) -> bool {
        matches!(e, Expr::Addr(..) | Expr::Get(_))
    }

    /// Works out an address as a memory operand over `rax` and `rcx`.
    pub(super) fn address(&mut self, e: &Expr) -> Result<Mem, String> {
        if let Expr::Elem {
            base,
            index,
            stride,
            line,
        } = e
        {
            return self.element(base, index, *stride, *line, Reg::Rax);
        }
        if let Some(m) = self.simple_address(e)? {
            return Ok(m);
        }
        self.expr(e)?;
        Ok(Mem::at(Reg::Rax, 0))
    }

    /// Puts the address of an object and an index into it where a bounds check
    /// can use them. An index that needs code ends up in `rax`; one that is in
    /// memory is loaded into `scratch`.
    fn object_and_index(
        &mut self,
        base: &Expr,
        index: &Expr,
        scratch: Reg,
    ) -> Result<(Mem, Opd), String> {
        let ready = self.operand(index);
        let (object, index) = if Self::is_simple_address(base) {
            let index = match ready {
                Some(o) => o,
                None => {
                    self.expr(index)?;
                    Opd::Reg(Reg::Rax)
                }
            };
            let object = self
                .simple_address(base)?
                .ok_or("internal error: not a simple address")?;
            (object, index)
        } else if let Some(o) = ready {
            self.expr(base)?;
            self.a.mov_rr(Reg::Rcx, Reg::Rax);
            (Mem::at(Reg::Rcx, 0), o)
        } else {
            self.expr(base)?;
            self.a.push_rax();
            self.expr(index)?;
            self.a.pop_reg(Reg::Rcx);
            (Mem::at(Reg::Rcx, 0), Opd::Reg(Reg::Rax))
        };
        let index = match index {
            Opd::Mem(d) => {
                self.a.load(scratch, d);
                Opd::Reg(scratch)
            }
            other => other,
        };
        Ok((object, index))
    }

    /// Compares the index with the length word as unsigned numbers, so a negative
    /// index fails too, and leaves for the error path when it is out of range.
    fn check_bounds(&mut self, object: Mem, index: Opd, line: u32) {
        let failed = match index {
            Opd::Imm(v) => {
                self.a.cmp_mem_imm(object, v);
                Cc::Be
            }
            Opd::Reg(r) => {
                self.a.cmp_mem(r, object);
                Cc::Ae
            }
            Opd::Mem(_) => unreachable!("an index in memory was loaded"),
        };
        let at = self.a.new_label();
        self.a.jcc(failed, at);
        self.cold.push(ColdPath {
            at,
            line,
            fault: Fault::Index { object, index },
        });
    }

    /// The address of a checked element, over `rcx` (or a variable register) and
    /// `scratch` (or a variable register).
    fn element(
        &mut self,
        base: &Expr,
        index: &Expr,
        stride: u32,
        line: u32,
        scratch: Reg,
    ) -> Result<Mem, String> {
        let (object, index) = self.object_and_index(base, index, scratch)?;
        self.check_bounds(object, index, line);
        let first = object.plus(8);
        let size = 8 * stride as i32;
        match index {
            Opd::Imm(v) => match v
                .checked_mul(size)
                .and_then(|by| first.disp.checked_add(by))
                .filter(|_| v >= 0)
            {
                Some(disp) => Ok(Mem { disp, ..first }),
                // Out of range for every object there can be: the check has left.
                None => Ok(first),
            },
            Opd::Reg(r) if stride == 1 => Ok(Mem {
                index: Some((r, 8)),
                ..first
            }),
            Opd::Reg(r) => {
                self.a.imul_rri(scratch, r, size);
                Ok(Mem {
                    index: Some((scratch, 1)),
                    ..first
                })
            }
            Opd::Mem(_) => unreachable!("an index in memory was loaded"),
        }
    }

    /// `rax` = byte `index` of the object `{len, bytes}` at `base`.
    pub(super) fn byte(&mut self, base: &Expr, index: &Expr, line: u32) -> Res {
        let (object, index) = self.object_and_index(base, index, Reg::Rax)?;
        self.check_bounds(object, index, line);
        let first = object.plus(8);
        let at = match index {
            Opd::Imm(v) if v >= 0 => first
                .disp
                .checked_add(v)
                .map_or(first, |disp| Mem { disp, ..first }),
            Opd::Reg(r) => Mem {
                index: Some((r, 1)),
                ..first
            },
            _ => first,
        };
        self.a.load_byte_mem(Reg::Rax, at);
        Ok(())
    }

    /// Whether the address can be formed without touching `rax`, once `rax`
    /// already holds the value to store.
    fn keeps_rax(&self, at: &Expr) -> bool {
        match at {
            Expr::Elem { base, index, .. } => {
                Self::is_simple_address(base) && self.operand(index).is_some()
            }
            other => Self::is_simple_address(other),
        }
    }

    /// Stores a word: the value first, then the address.
    pub(super) fn store(&mut self, at: &Expr, offset: i32, value: &Expr) -> Res {
        let ready = self
            .operand(value)
            .filter(|o| !matches!(o, Opd::Mem(_)) || !(at.has_call() || at.has_seq()));
        if let Some(o) = ready {
            let m = self.address(at)?.plus(offset);
            match o {
                Opd::Imm(v) => self.a.store_mem_imm(m, v),
                Opd::Reg(r) => self.a.store_mem(m, r),
                Opd::Mem(d) => {
                    self.a.load(Reg::Rdx, d);
                    self.a.store_mem(m, Reg::Rdx);
                }
            }
            return Ok(());
        }
        self.expr(value)?;
        if self.keeps_rax(at) {
            let m = match at {
                Expr::Elem {
                    base,
                    index,
                    stride,
                    line,
                } => self.element(base, index, *stride, *line, Reg::Rdx)?,
                other => self.address(other)?,
            };
            self.a.store_mem(m.plus(offset), Reg::Rax);
        } else {
            self.a.push_rax();
            let m = self.address(at)?.plus(offset);
            self.a.pop_reg(Reg::Rdx);
            self.a.store_mem(m, Reg::Rdx);
        }
        Ok(())
    }

    pub(super) fn store_byte(&mut self, at: &Expr, value: &Expr) -> Res {
        self.expr(value)?;
        self.a.push_rax();
        let m = self.address(at)?;
        self.a.pop_reg(Reg::Rdx);
        self.a.store_byte_mem(m, Reg::Rdx);
        Ok(())
    }

    /// Stores `value` in `count` words of a block, `step` bytes apart.
    pub(super) fn fill(
        &mut self,
        local: Local,
        offset: i32,
        count: usize,
        step: i32,
        value: &Expr,
    ) -> Res {
        self.expr(value)?;
        let first = self.block_disp(local)? + offset;
        if count <= UNROLLED_FILL_MAX {
            for i in 0..count as i32 {
                self.a.store(first + step * i, Reg::Rax);
            }
            return Ok(());
        }
        let top = self.a.new_label();
        self.a.mov_imm(Reg::Rcx, count as i64);
        self.a.lea_rbp(Reg::Rdx, first);
        self.a.bind(top);
        self.a.store_mem(Mem::at(Reg::Rdx, 0), Reg::Rax);
        self.a.alu_opd(Alu::Add, Reg::Rdx, Opd::Imm(step));
        self.a.alu_opd(Alu::Sub, Reg::Rcx, Opd::Imm(1));
        self.a.jcc(Cc::Ne, top);
        Ok(())
    }

    /// Offset in this function's data of the text object for `text`, emitted on
    /// first use.
    pub(super) fn text_object(&mut self, text: &str) -> usize {
        if let Some(&at) = self.texts.get(text) {
            return at;
        }
        let at = self.data.len();
        push_text(&mut self.data, text);
        self.texts.insert(text.to_string(), at);
        at
    }
}

/// Appends a text object: the length, the bytes, zeros up to a multiple of 8.
pub(crate) fn push_text(data: &mut Vec<u8>, text: &str) {
    data.extend_from_slice(&(text.len() as u64).to_le_bytes());
    data.extend_from_slice(text.as_bytes());
    data.resize(data.len().next_multiple_of(8), 0);
}
