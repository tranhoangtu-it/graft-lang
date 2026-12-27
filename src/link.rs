//! Linker: lays out the runtime stubs and the user functions in one `.text`, the
//! functions' read-only data after it, resolves calls and data references, and
//! asks the target (`pe.rs` or `elf.rs`) for the file headers around them.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::fs;
use std::hash::{BuildHasherDefault, Hasher};
use std::io;
use std::path::Path;

use crate::asm::{Asm, Reloc, Rt, Target};
use crate::codegen::FnCode;
use crate::{elf, pe, prelude};

/// The operating system an executable is built for. Both targets are x86-64.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Os {
    /// A PE32+ console executable over kernel32.
    Windows,
    /// A static ELF64 executable that talks to the kernel directly.
    Linux,
}

impl Os {
    /// The system the compiler itself runs on, where its output can be run.
    pub fn host() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }

    pub fn parse(name: &str) -> Option<Os> {
        match name {
            "windows" => Some(Os::Windows),
            "linux" => Some(Os::Linux),
            _ => None,
        }
    }

    /// File extension of an executable for this system, without the dot.
    pub fn exe_extension(self) -> &'static str {
        match self {
            Os::Windows => "exe",
            Os::Linux => "",
        }
    }
}

pub(crate) fn align(v: usize, a: usize) -> usize {
    v.div_ceil(a) * a
}

pub(crate) fn put16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}

pub(crate) fn put32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

pub(crate) fn put64(v: &mut Vec<u8>, x: u64) {
    v.extend_from_slice(&x.to_le_bytes());
}

/// The routines every program links with. `entry` must come first: it is
/// placed at the start of `.text`, where the headers point.
pub(crate) struct Runtime {
    pub entry: Asm,
    pub print: Asm,
    pub print_text: Asm,
    pub trap: Asm,
    pub map: Asm,
    pub unmap: Asm,
    pub heap: Asm,
}

/// Bytes of writable, zero-filled data every image carries: the words the heap
/// keeps its state in.
pub(crate) const BSS_LEN: usize = 4096;

/// What a target decides once it knows how big `.text` and the read-only data
/// are: the headers, where each part sits in the file and in memory, and any
/// bytes that follow the read-only data.
pub(crate) struct ImagePlan {
    /// Exactly `text_fo` bytes; `.text` starts right after them.
    pub headers: Vec<u8>,
    pub text_fo: usize,
    /// Addresses only matter relative to each other (displacements are
    /// RIP-relative), so a target may count from its image base or from zero.
    pub text_va: usize,
    pub rdata_fo: usize,
    pub rdata_va: usize,
    /// Address of the first of `BSS_LEN` writable bytes that start out zero.
    pub bss_va: usize,
    /// Address of the first import slot; `None` when the target has no imports.
    pub import_table_va: Option<usize>,
    /// Bytes after the read-only data, starting at file offset `tail_fo`.
    pub tail_fo: usize,
    pub tail: Vec<u8>,
    /// Size of the finished file; the tail is padded with zeros up to it.
    pub file_len: usize,
}

/// FNV-1a: function names are short and come from the user's own sources, so a
/// fast hash beats a collision-resistant one for the name table.
#[derive(Default)]
struct NameHasher(u64);

impl Hasher for NameHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut h = if self.0 == 0 {
            0xcbf2_9ce4_8422_2325
        } else {
            self.0
        };
        for &b in bytes {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        self.0 = h;
    }
}

/// One piece of code in `.text`: where it starts, and where its read-only data
/// starts inside the data section.
struct Unit<'a> {
    code: &'a [u8],
    relocs: &'a [Reloc],
    offset: usize,
    data_base: usize,
}

/// Places pieces of code one after another (each starting on 16 bytes) and
/// their data one after another, before anything is written.
#[derive(Default)]
struct Layout<'a> {
    units: Vec<Unit<'a>>,
    text_len: usize,
    rdata_len: usize,
}

impl<'a> Layout<'a> {
    /// Adds a piece and returns its offset in `.text`.
    fn add(&mut self, code: &'a [u8], relocs: &'a [Reloc], data_len: usize) -> usize {
        let offset = align(self.text_len, 16);
        self.units.push(Unit {
            code,
            relocs,
            offset,
            data_base: self.rdata_len,
        });
        self.text_len = offset + code.len();
        self.rdata_len += data_len;
        offset
    }
}

/// Writes a linked image to `path`. A Linux image written on a Unix machine
/// also gets the executable bit: a fresh file has none, so it could not run.
pub fn write_executable(path: &Path, image: &[u8], os: Os) -> io::Result<()> {
    fs::write(path, image)?;
    #[cfg(unix)]
    if os == Os::Linux {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    }
    let _ = os; // only the Unix branch looks at it
    Ok(())
}

/// Links runtime and user functions into a complete executable for `os`.
pub fn link<F: Borrow<FnCode>>(os: Os, fns: &[F]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    link_into(os, fns, &mut out)?;
    Ok(out)
}

/// Like [`link`], but writes the image into `out` (cleared first), so a caller
/// that links again and again keeps the buffer and its pages instead of
/// asking the system for fresh ones each time.
pub fn link_into<F: Borrow<FnCode>>(os: Os, fns: &[F], out: &mut Vec<u8>) -> Result<(), String> {
    let rt = match os {
        Os::Windows => pe::runtime(),
        Os::Linux => elf::runtime(),
    };
    let (entry_code, entry_relocs) = rt.entry.finish()?;
    let (print_code, print_relocs) = rt.print.finish()?;
    let (print_text_code, print_text_relocs) = rt.print_text.finish()?;
    let (trap_code, trap_relocs) = rt.trap.finish()?;
    let (map_code, map_relocs) = rt.map.finish()?;
    let (unmap_code, unmap_relocs) = rt.unmap.finish()?;
    let (heap_code, heap_relocs) = rt.heap.finish()?;
    // Code that talks to the heap lives in the prelude, linked only when used.
    let prelude: &[FnCode] = if fns.iter().any(|f| f.borrow().uses_prelude) {
        prelude::functions()?
    } else {
        &[]
    };

    let mut layout = Layout {
        units: Vec::with_capacity(fns.len() + prelude.len() + 7),
        ..Layout::default()
    };
    layout.add(&entry_code, &entry_relocs, 0); // offset 0 = entry point
    let print_off = layout.add(&print_code, &print_relocs, 0);
    let print_text_off = layout.add(&print_text_code, &print_text_relocs, 0);
    let trap_off = layout.add(&trap_code, &trap_relocs, 0);
    let map_off = layout.add(&map_code, &map_relocs, 0);
    let unmap_off = layout.add(&unmap_code, &unmap_relocs, 0);
    let heap_off = layout.add(&heap_code, &heap_relocs, 0);
    let mut func_off: HashMap<&str, usize, BuildHasherDefault<NameHasher>> =
        HashMap::with_capacity_and_hasher(fns.len() + prelude.len(), BuildHasherDefault::default());
    for f in fns.iter().map(Borrow::borrow).chain(prelude) {
        let off = layout.add(&f.code, &f.relocs, f.data.len());
        func_off.insert(f.name.as_str(), off);
    }

    let text_len = layout.text_len;
    let rdata_len = if layout.rdata_len == 0 {
        8
    } else {
        layout.rdata_len
    }; // a section cannot be empty
    let plan = match os {
        Os::Windows => pe::plan(text_len, rdata_len),
        Os::Linux => elf::plan(text_len, rdata_len),
    };

    // One allocation: headers, then `.text` written where it will stay, with
    // every displacement patched in place.
    out.clear();
    out.reserve(plan.file_len);
    out.extend_from_slice(&plan.headers);
    for u in &layout.units {
        out.resize(plan.text_fo + u.offset, 0xCC);
        out.extend_from_slice(u.code);
    }
    for u in &layout.units {
        for r in u.relocs {
            let at = u.offset + r.at; // in `.text`
            let next = at + 4; // the displacement is relative to the next instruction
            let disp = match &r.target {
                Target::Imp(i) => {
                    let table = plan
                        .import_table_va
                        .ok_or_else(|| format!("{os:?} executables have no imports"))?;
                    (table + 8 * pe::import_index(*i)) as i64 - (plan.text_va + next) as i64
                }
                Target::Data(offset) => {
                    (plan.rdata_va + u.data_base + offset) as i64 - (plan.text_va + next) as i64
                }
                Target::Func(n) => {
                    let dest = *func_off
                        .get(n.as_str())
                        .ok_or_else(|| format!("undefined function `{n}`"))?;
                    dest as i64 - next as i64
                }
                Target::Rt(Rt::Print) => print_off as i64 - next as i64,
                Target::Rt(Rt::PrintText) => print_text_off as i64 - next as i64,
                Target::Rt(Rt::Trap) => trap_off as i64 - next as i64,
                Target::Rt(Rt::Map) => map_off as i64 - next as i64,
                Target::Rt(Rt::Unmap) => unmap_off as i64 - next as i64,
                Target::Rt(Rt::Heap) => heap_off as i64 - next as i64,
                Target::Bss(offset) => (plan.bss_va + offset) as i64 - (plan.text_va + next) as i64,
            };
            let at = plan.text_fo + at;
            out[at..at + 4].copy_from_slice(&(disp as i32).to_le_bytes());
        }
    }
    out.resize(plan.rdata_fo, 0);
    for f in fns.iter().map(Borrow::borrow).chain(prelude) {
        out.extend_from_slice(&f.data);
    }
    out.resize(plan.rdata_fo + rdata_len, 0); // the empty-section filler, when there was no data
    out.resize(plan.tail_fo, 0);
    out.extend_from_slice(&plan.tail);
    out.resize(plan.file_len, 0);
    Ok(())
}
