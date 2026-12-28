//! The Windows target: the entry of the process, one stub to call kernel32, and
//! the PE32+ headers of a console executable. What the runtime does with the
//! system is written in Graft, in `prelude/windows.gft`.

use crate::asm::{Asm, Reg};
use crate::link::{align, put16, put32, put64, ImagePlan, Runtime, BSS_LEN};

const IMAGE_BASE: u64 = 0x1_4000_0000;
const SECTION_ALIGN: usize = 0x1000;
const FILE_ALIGN: usize = 0x200;
const TEXT_RVA: usize = 0x1000;

/// The functions of kernel32 a program can call. `prelude/windows.gft` refers to
/// them by their place in this list.
const IMPORTS: [&str; 23] = [
    "ExitProcess",
    "GetStdHandle",
    "WriteFile",
    "ReadFile",
    "VirtualAlloc",
    "VirtualFree",
    "GetConsoleMode",
    "CreateFileW",
    "CloseHandle",
    "GetLastError",
    "GetCommandLineW",
    "WriteConsoleW",
    "ReadConsoleW",
    "GetFileAttributesW",
    "CreateDirectoryW",
    "DeleteFileW",
    "FindFirstFileW",
    "FindNextFileW",
    "FindClose",
    "GetEnvironmentVariableW",
    "GetSystemTimeAsFileTime",
    "QueryPerformanceCounter",
    "QueryPerformanceFrequency",
];

// Layout of `.idata`: import descriptors (2 x 20), lookup table, address table,
// names. Each table ends with a zero entry.
const TABLE_LEN: usize = 8 * (IMPORTS.len() + 1);
const ILT_OFF: usize = 40;
const IAT_OFF: usize = ILT_OFF + TABLE_LEN;
const NAMES_OFF: usize = IAT_OFF + TABLE_LEN;

pub(crate) fn runtime(entry: &str) -> Runtime {
    Runtime {
        entry: runtime_entry(entry),
        system: runtime_system(),
        heap: runtime_heap(),
    }
}

/// Process entry: align the stack, call the entry function, then `__end`, which
/// does not come back.
fn runtime_entry(entry: &str) -> Asm {
    let mut a = Asm::new();
    a.raw(&[0x48, 0x83, 0xEC, 0x28]); // sub rsp, 40 (aligns to 16, leaves shadow space)
    a.call_func(entry);
    a.call_func("__end");
    a.raw(&[0xCC]);
    a
}

/// `system(which, a, b, c, d, e, f, g)`: calls import number `which` the way
/// Windows wants it: four arguments in registers, room for them on the stack, the
/// others above that, and the stack aligned to 16 bytes. Arguments a function
/// does not have do no harm.
fn runtime_system() -> Asm {
    let mut a = Asm::new();
    a.prologue();
    a.raw(&[0x48, 0x83, 0xEC, 0x40]); // sub rsp, 64
    a.raw(&[0x48, 0x83, 0xE4, 0xF0]); // and rsp, -16
    a.load(Reg::Rcx, 24);
    a.load(Reg::Rdx, 32);
    a.load(Reg::R8, 40);
    a.load(Reg::R9, 48);
    for (from, to) in [(56, 32), (64, 40), (72, 48)] {
        a.load(Reg::Rax, from);
        a.store_rsp(to, Reg::Rax);
    }
    a.load(Reg::Rax, 16);
    a.lea_r11_imports();
    a.raw(&[0x41, 0xFF, 0x14, 0xC3]); // call [r11+rax*8]
    a.epilogue();
    a
}

/// `heap()`: the address of the runtime's state words.
fn runtime_heap() -> Asm {
    let mut a = Asm::new();
    a.prologue();
    a.lea_bss(Reg::Rax, 0);
    a.epilogue();
    a
}

fn build_idata(rva: usize) -> Vec<u8> {
    let mut names: Vec<u8> = Vec::new();
    let mut name_offs = Vec::new();
    for name in IMPORTS {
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
        base: IMAGE_BASE,
        bss_va: idata_rva + bss_off,
        import_table_va: Some(idata_rva + IAT_OFF),
        tail_fo: idata_fo,
        tail: idata,
        file_len: idata_fo + idata_raw,
    }
}
