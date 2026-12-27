//! The Windows target: runtime stubs over kernel32 and the PE32+ headers of a
//! console executable that imports only `GetStdHandle`, `WriteFile`,
//! `ExitProcess`, `VirtualAlloc` and `VirtualFree`.

use crate::asm::{Asm, Cc, Imp, Reg, Rt};
use crate::link::{align, put16, put32, put64, ImagePlan, Runtime, BSS_LEN};

const IMAGE_BASE: u64 = 0x1_4000_0000;
const SECTION_ALIGN: usize = 0x1000;
const FILE_ALIGN: usize = 0x200;
const TEXT_RVA: usize = 0x1000;

const IMPORTS: [(Imp, &str); 5] = [
    (Imp::GetStdHandle, "GetStdHandle"),
    (Imp::WriteFile, "WriteFile"),
    (Imp::ExitProcess, "ExitProcess"),
    (Imp::VirtualAlloc, "VirtualAlloc"),
    (Imp::VirtualFree, "VirtualFree"),
];

// Layout of `.idata`: import descriptors (2 x 20), lookup table, address table,
// names. Each table ends with a zero entry.
const TABLE_LEN: usize = 8 * (IMPORTS.len() + 1);
const ILT_OFF: usize = 40;
const IAT_OFF: usize = ILT_OFF + TABLE_LEN;
const NAMES_OFF: usize = IAT_OFF + TABLE_LEN;

pub(crate) fn import_index(i: Imp) -> usize {
    IMPORTS.iter().position(|(x, _)| *x == i).unwrap_or(0)
}

pub(crate) fn runtime() -> Runtime {
    Runtime {
        entry: runtime_entry(),
        print: runtime_print(),
        print_text: runtime_print_text(),
        trap: runtime_trap(),
        map: runtime_map(),
        unmap: runtime_unmap(),
        heap: runtime_heap(),
    }
}

/// `map(bytes)`: `VirtualAlloc` committed read-write pages (zeroed by the
/// system). Running out of memory traps instead of returning.
fn runtime_map() -> Asm {
    let mut a = Asm::new();
    let ok = a.new_label();
    a.prologue();
    a.raw(&[0x48, 0x83, 0xEC, 0x20]); // sub rsp, 32 (shadow space)
    a.raw(&[0x48, 0x83, 0xE4, 0xF0]); // and rsp, -16
    a.raw(&[0x31, 0xC9]); // xor ecx, ecx (any address)
    a.raw(&[0x48, 0x8B, 0x55, 0x10]); // mov rdx, [rbp+16] (bytes)
    a.raw(&[0x41, 0xB8, 0x00, 0x30, 0x00, 0x00]); // mov r8d, MEM_COMMIT | MEM_RESERVE
    a.raw(&[0x41, 0xB9, 0x04, 0x00, 0x00, 0x00]); // mov r9d, PAGE_READWRITE
    a.call_imp(Imp::VirtualAlloc);
    a.test_rax_rax();
    a.jcc(Cc::Ne, ok);
    a.call_rt(Rt::Trap);
    a.bind(ok);
    a.epilogue();
    a
}

/// `unmap(address, bytes)`: `VirtualFree` with `MEM_RELEASE`, which wants the
/// size as 0 and the address that `map` returned. A call the system refuses
/// traps: memory that silently stays mapped would be a leak nothing reports.
fn runtime_unmap() -> Asm {
    let mut a = Asm::new();
    let ok = a.new_label();
    a.prologue();
    a.raw(&[0x48, 0x83, 0xEC, 0x20]); // sub rsp, 32 (shadow space)
    a.raw(&[0x48, 0x83, 0xE4, 0xF0]); // and rsp, -16
    a.raw(&[0x48, 0x8B, 0x4D, 0x10]); // mov rcx, [rbp+16] (address)
    a.raw(&[0x31, 0xD2]); // xor edx, edx
    a.raw(&[0x41, 0xB8, 0x00, 0x80, 0x00, 0x00]); // mov r8d, MEM_RELEASE
    a.call_imp(Imp::VirtualFree);
    a.raw(&[0x85, 0xC0]); // test eax, eax (a BOOL: zero is failure)
    a.jcc(Cc::Ne, ok);
    a.call_rt(Rt::Trap);
    a.bind(ok);
    a.epilogue();
    a
}

/// `heap()`: the address of the heap's state words.
fn runtime_heap() -> Asm {
    let mut a = Asm::new();
    a.prologue();
    a.lea_bss(Reg::Rax, 0);
    a.epilogue();
    a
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

/// File offset of `.text`; the headers fill the first `FILE_ALIGN` bytes.
const TEXT_FO: usize = 0x200;

/// Where everything goes for a `.text` of `text_len` bytes and read-only data of
/// `rdata_len` bytes, with the PE headers that describe it.
pub(crate) fn plan(text_len: usize, rdata_len: usize) -> ImagePlan {
    let rdata_rva = align(TEXT_RVA + text_len, SECTION_ALIGN);
    let idata_rva = align(rdata_rva + rdata_len, SECTION_ALIGN);
    let idata = build_idata(idata_rva);
    let (idata_len, idata_raw) = (idata.len(), align(idata.len(), FILE_ALIGN));
    // The loader zero-fills what a section's virtual size has beyond its file
    // bytes, and `.idata` is writable: the heap's words go there.
    let bss_off = align(idata_len, 16);
    let idata_vsize = bss_off + BSS_LEN;
    let (text_raw, rdata_raw) = (align(text_len, FILE_ALIGN), align(rdata_len, FILE_ALIGN));
    let size_of_image = idata_rva + align(idata_vsize, SECTION_ALIGN);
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
    dirs[12] = ((idata_rva + IAT_OFF) as u32, TABLE_LEN as u32); // import address table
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
        idata_vsize,
        idata_rva,
        idata_raw,
        idata_fo,
        0xC000_0040,
    );
    out.resize(text_fo, 0);
    ImagePlan {
        headers: out,
        text_fo,
        text_va: TEXT_RVA,
        rdata_fo,
        rdata_va: rdata_rva,
        bss_va: idata_rva + bss_off,
        import_table_va: Some(idata_rva + IAT_OFF),
        tail_fo: idata_fo,
        tail: idata,
        file_len: idata_fo + idata_raw,
    }
}
