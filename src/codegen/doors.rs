//! The doors of a function, see `lower/doors.rs`: what a loop does at the end of a round to
//! go on in later code, and where such a loop comes in.

use super::plan::Plan;
use super::{enter_frame, slot_disp, Gen, Loc, Res};
use crate::asm::{Asm, Cc, Label, Mem, Reg, Target};
use crate::ir::Func;

/// Where a loop goes on that comes in through a door, and the code before that.
#[derive(Clone, Copy)]
pub(super) struct Way {
    pub(super) goes_on: Label,
    pub(super) comes_in: Label,
}

impl Gen<'_> {
    /// The end of a round. The linker's code for the door leaves the address where the newest
    /// code comes in in `r11`, and "equal" when that is this code.
    pub(super) fn door(&mut self, door: usize) -> Res {
        let f = self.func;
        let door_ = &f.doors[door];
        if door_.key.is_empty() {
            return Ok(());
        }
        let Loc::Block(record) = self.locs[door_.record] else {
            return Err("internal error: a door without a record".to_string());
        };
        let stay = self.a.new_label();
        self.a.call_with(Target::Door(door));
        self.a.jcc(Cc::E, stay);
        for (i, l) in door_.words.iter().enumerate() {
            self.load_local(Reg::Rax, *l);
            self.a.store(record + 8 * i as i32, Reg::Rax);
        }
        self.a.lea_rbp(Reg::Rdi, record);
        self.a.call_reg(Reg::R11);
        let epilogue = self.epilogue;
        self.a.jmp(epilogue);
        self.a.bind(stay);
        Ok(())
    }
}

/// The code through which loops come in, with the address of their words in `rdi`: it makes
/// the same frame as the function itself and goes to the loop.
pub(super) fn write_ways(
    a: &mut Asm,
    f: &Func,
    plan: &Plan,
    saved: &[Reg],
    locs: &[Loc],
    ways: &[Way],
) {
    for (door, way) in f.doors.iter().zip(ways).filter(|(d, _)| !d.key.is_empty()) {
        a.bind(way.comes_in);
        enter_frame(a, plan, saved);
        for (i, l) in door.words.iter().enumerate() {
            let from = Mem::at(Reg::Rdi, 8 * i as i32);
            match locs[*l] {
                Loc::Reg(r) => a.load_mem(r, from),
                Loc::Slot(d) | Loc::Block(d) => {
                    a.load_mem(Reg::Rax, from);
                    a.store(d, Reg::Rax);
                }
            }
        }
        a.jmp(way.goes_on);
    }
}

/// The start of a frame: room for the variables, and the registers of the caller.
pub(super) fn save_registers(a: &mut Asm, saved: &[Reg]) {
    for (i, r) in saved.iter().enumerate() {
        a.store(slot_disp(i), *r);
    }
}
