//! Linker for the debug tier: lays out runtime stubs and user functions in one
//! `.text`, the functions' read-only data in `.rdata`, resolves calls and data
//! references, and writes a PE32+ console executable that imports only
//! `GetStdHandle`, `WriteFile` and `ExitProcess` from kernel32.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::asm::{Asm, Cc, Imp, Reloc, Rt, Target};
use crate::codegen::FnCode;

const IMAGE_BASE: u64 = 0x1_4000_0000;
const SECTION_ALIGN: usize = 0x1000;
const FILE_ALIGN: usize = 0x200;
const TEXT_RVA: usize = 0x1000;

const IMPORTS: [(Imp, &str); 3] = [
    (Imp::GetStdHandle, "GetStdHandle"),
    (Imp::WriteFile, "WriteFile"),
    (Imp::ExitProcess, "ExitProcess"),
];

// Layout of `.idata`: import descriptors (2 x 20), lookup table, address table, names.
const ILT_OFF: usize = 40;
const IAT_OFF: usize = 72;
const NAMES_OFF: usize = 104;

fn import_index(i: Imp) -> usize {
    IMPORTS.iter().position(|(x, _)| *x == i).unwrap_or(0)
}

fn align(v: usize, a: usize) -> usize {
    v.div_ceil(a) * a
}

fn put16(w: &mut Vec<u8>, v: u16) {
    w.extend_from_slice(&v.to_le_bytes());
}

fn put32(w: &mut Vec<u8>, v: u32) {
    w.extend_from_slice(&v.to_le_bytes());
}

fn put64(w: &mut Vec<u8>, v: u64) {
    w.extend_from_slice(&v.to_le_bytes());
}

/// Process entry: align the stack, call `main`, exit with code 0.
fn runtime_entry() -> Asm {
    let mut a = Asm::new();
    a.raw(&[0x48, 0x83, 0xEC, 0x28]); // sub rsp, 40 (aligns to 16, leaves shadow space)
    a.call_func("main");
    a.raw(&[0x31, 0xC9]); // xor ecx, ecx
    a.call_imp(Imp::ExitProcess);
    a.raw(&[0xCC]);
    a
}

/// Runtime trap (division by zero): exit with code 101.
fn runtime_trap() -> Asm {
    let mut a = Asm::new();
    a.raw(&[0xB9, 0x65, 0x00, 0x00, 0x00]); // mov ecx, 101
    a.raw(&[0x48, 0x83, 0xE4, 0xF0]); // and rsp, -16
    a.raw(&[0x48, 0x83, 0xEC, 0x20]); // sub rsp, 32
    a.call_imp(Imp::ExitProcess);
    a.raw(&[0xCC]);
    a
}

/// `print(i64)`: formats the argument at `[rbp+16]` as decimal plus newline and
/// writes it to stdout. Re-aligns the stack itself so callers never have to.
///
/// Frame below the aligned rsp: [0,32) shadow, [32] 5th arg, [40] bytes written,
/// [48,80) digit buffer (filled from the end).
fn runtime_print() -> Asm {
    let mut a = Asm::new();
    let positive = a.new_label();
    let digits = a.new_label();
    let no_sign = a.new_label();
    a.prologue();
    a.raw(&[0x48, 0x83, 0xEC, 0x60]); // sub rsp, 96
    a.raw(&[0x48, 0x83, 0xE4, 0xF0]); // and rsp, -16
    a.load_rbp(16); // mov rax, [rbp+16]
    a.raw(&[0x48, 0x8D, 0x74, 0x24, 0x4F]); // lea rsi, [rsp+79]
    a.raw(&[0xC6, 0x06, 0x0A]); // mov byte [rsi], 10
    a.raw(&[0x48, 0x89, 0xF7]); // mov rdi, rsi
    a.mov_rcx_rax(); // keep the original for the sign test
    a.test_rax_rax();
    a.jcc(Cc::Ns, positive);
    a.neg_rax(); // rax = unsigned magnitude (i64::MIN stays 2^63)
    a.bind(positive);
    a.raw(&[0x41, 0xB8, 0x0A, 0x00, 0x00, 0x00]); // mov r8d, 10
    a.bind(digits);
    a.raw(&[0x31, 0xD2]); // xor edx, edx
    a.raw(&[0x49, 0xF7, 0xF0]); // div r8
    a.raw(&[0x80, 0xC2, 0x30]); // add dl, '0'
    a.raw(&[0x48, 0xFF, 0xCF]); // dec rdi
    a.raw(&[0x88, 0x17]); // mov [rdi], dl
    a.test_rax_rax();
    a.jcc(Cc::Ne, digits);
    a.test_rcx_rcx();
    a.jcc(Cc::Ns, no_sign);
    a.raw(&[0x48, 0xFF, 0xCF]); // dec rdi
    a.raw(&[0xC6, 0x07, 0x2D]); // mov byte [rdi], '-'
    a.bind(no_sign);
    a.raw(&[0xB9, 0xF5, 0xFF, 0xFF, 0xFF]); // mov ecx, -11 (STD_OUTPUT_HANDLE)
    a.call_imp(Imp::GetStdHandle);
    a.mov_rcx_rax(); // handle
    a.raw(&[0x48, 0x89, 0xFA]); // mov rdx, rdi (buffer)
    a.raw(&[0x49, 0x89, 0xF0]); // mov r8, rsi
    a.raw(&[0x49, 0x29, 0xF8]); // sub r8, rdi
    a.raw(&[0x49, 0xFF, 0xC0]); // inc r8 (length)
    a.raw(&[0x4C, 0x8D, 0x4C, 0x24, 0x28]); // lea r9, [rsp+40] (bytes written)
    a.raw(&[0x48, 0xC7, 0x44, 0x24, 0x20, 0, 0, 0, 0]); // mov qword [rsp+32], 0
    a.call_imp(Imp::WriteFile);
    a.epilogue();
    a
}

/// `print_text(text)`: writes the bytes of the text object whose address is at
/// `[rbp+16]` to stdout, with no newline added.
fn runtime_print_text() -> Asm {
    let mut a = Asm::new();
    a.prologue();
    a.raw(&[0x48, 0x83, 0xEC, 0x60]); // sub rsp, 96
    a.raw(&[0x48, 0x83, 0xE4, 0xF0]); // and rsp, -16
    a.raw(&[0x48, 0x8B, 0x75, 0x10]); // mov rsi, [rbp+16] (kernel32 keeps rsi)
    a.raw(&[0xB9, 0xF5, 0xFF, 0xFF, 0xFF]); // mov ecx, -11 (STD_OUTPUT_HANDLE)
    a.call_imp(Imp::GetStdHandle);
    a.mov_rcx_rax(); // handle
    a.raw(&[0x48, 0x8D, 0x56, 0x08]); // lea rdx, [rsi+8] (the bytes)
    a.raw(&[0x4C, 0x8B, 0x06]); // mov r8, [rsi] (length)
    a.raw(&[0x4C, 0x8D, 0x4C, 0x24, 0x28]); // lea r9, [rsp+40] (bytes written)
    a.raw(&[0x48, 0xC7, 0x44, 0x24, 0x20, 0, 0, 0, 0]); // mov qword [rsp+32], 0
    a.call_imp(Imp::WriteFile);
    a.epilogue();
    a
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

/// One piece of code in `.text`: the runtime stubs and the user functions.
struct Unit<'a> {
    code: &'a [u8],
    relocs: &'a [Reloc],
    /// Where the code starts in `.text`.
    offset: usize,
    /// Where this unit's own read-only data starts in `.rdata`.
    data_base: usize,
}

/// Where everything goes, worked out before any byte is written so the image
/// can be allocated once and filled in place.
#[derive(Default)]
struct Layout<'a> {
    units: Vec<Unit<'a>>,
    text_len: usize,
    rdata_len: usize,
}

impl<'a> Layout<'a> {
    /// Places `code` at the next 16-byte boundary; returns its offset in `.text`.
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
fn build_idata(rva: usize) -> Vec<u8> {
    let mut names: Vec<u8> = Vec::new();
    let mut name_offs = Vec::new();
    for (_, name) in IMPORTS {
        name_offs.push(NAMES_OFF + names.len());
        names.extend_from_slice(&[0, 0]); // hint
        names.extend_from_slice(name.as_bytes());
        names.push(0);
        if names.len() % 2 == 1 {
            names.push(0);
        }
    }
    let dll_off = NAMES_OFF + names.len();
    names.extend_from_slice(b"KERNEL32.dll\0");

    let mut w = Vec::new();
    put32(&mut w, (rva + ILT_OFF) as u32); // OriginalFirstThunk
    put32(&mut w, 0); // TimeDateStamp
    put32(&mut w, 0); // ForwarderChain
    put32(&mut w, (rva + dll_off) as u32); // Name
    put32(&mut w, (rva + IAT_OFF) as u32); // FirstThunk
    w.extend_from_slice(&[0u8; 20]); // terminating descriptor
    for _ in 0..2 {
        // lookup table, then address table (identical until the loader binds it)
        for o in &name_offs {
            put64(&mut w, (rva + o) as u64);
        }
        put64(&mut w, 0);
    }
    w.extend_from_slice(&names);
    w
}

/// Offsets, sizes and addresses the PE headers describe.
struct Sizes {
    text_len: usize,
    text_raw: usize,
    rdata_len: usize,
    rdata_raw: usize,
    idata_len: usize,
    idata_raw: usize,
    rdata_rva: usize,
    idata_rva: usize,
    size_of_image: usize,
}

/// File offset of `.text`; the headers fill the first `FILE_ALIGN` bytes.
const TEXT_FO: usize = 0x200;

/// The DOS, COFF and optional headers and the three section headers, padded
/// to `TEXT_FO`.
fn headers(s: &Sizes) -> Vec<u8> {
    let Sizes {
        text_len,
        text_raw,
        rdata_len,
        rdata_raw,
        idata_len,
        idata_raw,
        rdata_rva,
        idata_rva,
        size_of_image,
    } = *s;
    let text_fo = TEXT_FO;
    let rdata_fo = text_fo + text_raw;
    let idata_fo = rdata_fo + rdata_raw;
    let mut out: Vec<u8> = Vec::with_capacity(text_fo); // DOS header: only "MZ" and the offset of the PE header matter.
    out.extend_from_slice(b"MZ");
    out.resize(0x3C, 0);
    put32(&mut out, 0x40);
    out.resize(0x40, 0);
    out.extend_from_slice(b"PE\0\0");
    // COFF header
    put16(&mut out, 0x8664); // x86-64
    put16(&mut out, 3); // sections
    put32(&mut out, 0);
    put32(&mut out, 0);
    put32(&mut out, 0);
    put16(&mut out, 0xF0); // optional header size
    put16(&mut out, 0x0023); // executable, relocations stripped, large address aware
                             // Optional header (PE32+)
    put16(&mut out, 0x20B);
    out.extend_from_slice(&[14, 0]); // linker version
    put32(&mut out, text_raw as u32); // SizeOfCode
    put32(&mut out, (rdata_raw + idata_raw) as u32); // SizeOfInitializedData
    put32(&mut out, 0);
    put32(&mut out, TEXT_RVA as u32); // entry point
    put32(&mut out, TEXT_RVA as u32); // BaseOfCode
    put64(&mut out, IMAGE_BASE);
    put32(&mut out, SECTION_ALIGN as u32);
    put32(&mut out, FILE_ALIGN as u32);
    for v in [6u16, 0, 0, 0, 6, 0] {
        put16(&mut out, v); // OS, image, subsystem versions
    }
    put32(&mut out, 0); // Win32VersionValue
    put32(&mut out, size_of_image as u32);
    put32(&mut out, 0x200); // SizeOfHeaders
    put32(&mut out, 0); // checksum
    put16(&mut out, 3); // console subsystem
    put16(&mut out, 0x8100); // NX compatible, terminal server aware
    put64(&mut out, 0x100_0000); // stack reserve 16 MiB
    put64(&mut out, 0x1_0000); // stack commit
    put64(&mut out, 0x10_0000); // heap reserve
    put64(&mut out, 0x1000); // heap commit
    put32(&mut out, 0);
    put32(&mut out, 16); // data directories
    let mut dirs = [(0u32, 0u32); 16];
    dirs[1] = (idata_rva as u32, 40); // import table
    dirs[12] = ((idata_rva + IAT_OFF) as u32, 32); // import address table
    for (rva, size) in dirs {
        put32(&mut out, rva);
        put32(&mut out, size);
    }
    // Section headers
    let section = |out: &mut Vec<u8>,
                   name: &[u8; 8],
                   vsize: usize,
                   rva: usize,
                   raw: usize,
                   fo: usize,
                   flags: u32| {
        out.extend_from_slice(name);
        put32(out, vsize as u32);
        put32(out, rva as u32);
        put32(out, raw as u32);
        put32(out, fo as u32);
        put32(out, 0);
        put32(out, 0);
        put16(out, 0);
        put16(out, 0);
        put32(out, flags);
    };
    section(
        &mut out,
        b".text\0\0\0",
        text_len,
        TEXT_RVA,
        text_raw,
        text_fo,
        0x6000_0020,
    );
    section(
        &mut out,
        b".rdata\0\0",
        rdata_len,
        rdata_rva,
        rdata_raw,
        rdata_fo,
        0x4000_0040,
    );
    section(
        &mut out,
        b".idata\0\0",
        idata_len,
        idata_rva,
        idata_raw,
        idata_fo,
        0xC000_0040,
    );
    out.resize(text_fo, 0);
    out
}

/// Links runtime and user functions into a complete `.exe` image.
pub fn link<F: Borrow<FnCode>>(fns: &[F]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    link_into(fns, &mut out)?;
    Ok(out)
}

/// Like [`link`], but writes the image into `out` (cleared first), so a caller
/// that links again and again keeps the buffer and its pages instead of
/// asking the system for fresh ones each time.
pub fn link_into<F: Borrow<FnCode>>(fns: &[F], out: &mut Vec<u8>) -> Result<(), String> {
    let (entry_code, entry_relocs) = runtime_entry().finish()?;
    let (print_code, print_relocs) = runtime_print().finish()?;
    let (print_text_code, print_text_relocs) = runtime_print_text().finish()?;
    let (trap_code, trap_relocs) = runtime_trap().finish()?;

    let mut layout = Layout {
        units: Vec::with_capacity(fns.len() + 4),
        ..Layout::default()
    };
    layout.add(&entry_code, &entry_relocs, 0); // offset 0 = entry point
    let print_off = layout.add(&print_code, &print_relocs, 0);
    let print_text_off = layout.add(&print_text_code, &print_text_relocs, 0);
    let trap_off = layout.add(&trap_code, &trap_relocs, 0);
    let mut func_off: HashMap<&str, usize, BuildHasherDefault<NameHasher>> =
        HashMap::with_capacity_and_hasher(fns.len(), BuildHasherDefault::default());
    for f in fns {
        let f: &FnCode = f.borrow();
        let off = layout.add(&f.code, &f.relocs, f.data.len());
        func_off.insert(f.name.as_str(), off);
    }

    let text_len = layout.text_len;
    let rdata_len = if layout.rdata_len == 0 {
        8
    } else {
        layout.rdata_len
    }; // a section cannot be empty
    let rdata_rva = align(TEXT_RVA + text_len, SECTION_ALIGN);
    let idata_rva = align(rdata_rva + rdata_len, SECTION_ALIGN);
    let idata = build_idata(idata_rva);
    let sizes = Sizes {
        text_len,
        text_raw: align(text_len, FILE_ALIGN),
        rdata_len,
        rdata_raw: align(rdata_len, FILE_ALIGN),
        idata_len: idata.len(),
        idata_raw: align(idata.len(), FILE_ALIGN),
        rdata_rva,
        idata_rva,
        size_of_image: idata_rva + align(idata.len(), SECTION_ALIGN),
    };
    let rdata_fo = TEXT_FO + sizes.text_raw;
    let idata_fo = rdata_fo + sizes.rdata_raw;

    // One allocation: headers, then `.text` written where it will stay, with
    // every displacement patched in place.
    out.clear();
    out.reserve(idata_fo + sizes.idata_raw);
    out.extend_from_slice(&headers(&sizes));
    for u in &layout.units {
        out.resize(TEXT_FO + u.offset, 0xCC);
        out.extend_from_slice(u.code);
    }
    for u in &layout.units {
        for r in u.relocs {
            let at = u.offset + r.at; // in `.text`
            let disp = match &r.target {
                Target::Imp(i) => {
                    let iat_rva = idata_rva + IAT_OFF + 8 * import_index(*i);
                    iat_rva as i64 - (TEXT_RVA as i64 + at as i64 + 4)
                }
                Target::Data(offset) => {
                    (rdata_rva + u.data_base + offset) as i64 - (TEXT_RVA as i64 + at as i64 + 4)
                }
                Target::Func(n) => {
                    let dest = *func_off
                        .get(n.as_str())
                        .ok_or_else(|| format!("undefined function `{n}`"))?;
                    dest as i64 - (at as i64 + 4)
                }
                Target::Rt(Rt::Print) => print_off as i64 - (at as i64 + 4),
                Target::Rt(Rt::PrintText) => print_text_off as i64 - (at as i64 + 4),
                Target::Rt(Rt::Trap) => trap_off as i64 - (at as i64 + 4),
            };
            let at = TEXT_FO + at;
            out[at..at + 4].copy_from_slice(&(disp as i32).to_le_bytes());
        }
    }
    out.resize(rdata_fo, 0);
    for f in fns {
        let f: &FnCode = f.borrow();
        out.extend_from_slice(&f.data);
    }
    out.resize(rdata_fo + rdata_len, 0); // the empty-section filler, when there was no data
    out.resize(idata_fo, 0);
    out.extend_from_slice(&idata);
    out.resize(idata_fo + sizes.idata_raw, 0);
    Ok(())
}
