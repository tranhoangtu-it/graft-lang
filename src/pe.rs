//! The Windows target: the entry of the process, one stub to call kernel32, and
//! the PE32+ headers of a console executable. What the runtime does with the
//! system is written in Graft, in `prelude/windows.gft`.

use crate::asm::{Asm, Cc, Reg};
use crate::link::{
    align, map_area, put16, put32, put64, ImagePlan, Runtime, BEGIN, BSS_LEN, END, FAULT,
    STACK_BYTES, START_THREAD, THREAD_MAIN,
};

/// Where the image would like to be. The system moves it to a random place, which
/// makes it harder to use a mistake in a program for an attack.
const IMAGE_BASE: u64 = 0x1_4000_0000;
const SECTION_ALIGN: usize = 0x1000;
const FILE_ALIGN: usize = 0x200;
const TEXT_RVA: usize = 0x1000;

/// The functions of kernel32 a program can call. `prelude/windows.gft` refers to
/// them by their place in this list.
const IMPORTS: [&str; 28] = [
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
    "SetThreadStackGuarantee",
    "AddVectoredExceptionHandler",
    "GetFullPathNameW",
    "LoadLibraryA",
    "GetProcAddress",
];

/// The ones after them in a program that gets other code while it runs.
const HOT_IMPORTS: [&str; 2] = ["CreateFileMappingW", "MapViewOfFileEx"];

fn imports(hot: bool) -> impl Iterator<Item = &'static str> {
    let more = if hot { &HOT_IMPORTS[..] } else { &[] };
    IMPORTS.iter().chain(more).copied()
}

// Layout of `.idata`: import descriptors (2 x 20), lookup table, address table,
// names. Each table ends with a zero entry.
const ILT_OFF: usize = 40;

fn table_len(hot: bool) -> usize {
    8 * (imports(hot).count() + 1)
}

fn iat_off(hot: bool) -> usize {
    ILT_OFF + table_len(hot)
}

/// The slot for values of a thread that `__begin` takes for the state of the runtime. The
/// system hands out the lower ones first, so nobody else gets it.
pub(crate) const THREAD_SLOT: u32 = 63;
/// Where that slot is, from what the register `gs` leads to.
pub(crate) const THREAD_STATE: u32 = 0x1480 + 8 * THREAD_SLOT;

/// `mapped` says where a program that gets other code while it runs finds it, and how much
/// room there is.
pub(crate) fn runtime(entry: &str, mapped: Option<(u64, u64)>, threads: bool) -> Runtime {
    let mut called = vec![(HANDLER, runtime_handler()), (CALL, runtime_call())];
    if threads {
        called.push((START_THREAD, runtime_start_thread()));
        called.push((THREAD_ENTRY, runtime_thread_entry()));
    }
    Runtime {
        entry: runtime_entry(entry, mapped, threads),
        system: runtime_system(),
        heap: runtime_heap(),
        called,
    }
}

/// Where the system starts a thread.
const THREAD_ENTRY: &str = "thread entry";

/// `start_thread(create, stack, state, 0, 0)`: asks `CreateThread` for a thread with so many
/// bytes of stack, which finds its state of the runtime at the address `state`.
fn runtime_start_thread() -> Asm {
    let mut a = Asm::new();
    a.prologue();
    a.sub_rsp(48);
    a.raw(&[0x48, 0x83, 0xE4, 0xF0]); // and rsp, -16
    a.raw(&[0x31, 0xC9]); // xor ecx, ecx (nobody else gets the handle)
    a.load(Reg::Rdx, 24);
    a.lea_func(Reg::R8, THREAD_ENTRY);
    a.load(Reg::R9, 32);
    // STACK_SIZE_PARAM_IS_A_RESERVATION, and no place for its number
    a.store_rsp_imm(32, 0x10000);
    a.store_rsp_imm(40, 0);
    a.load(Reg::Rax, 16);
    a.call_reg(Reg::Rax);
    a.epilogue();
    a
}

/// `entry(state)` as the system calls it: `__thread_main` does not come back.
fn runtime_thread_entry() -> Asm {
    let mut a = Asm::new();
    a.raw(&[0x48, 0x83, 0xEC, 0x28]); // sub rsp, 40
    store_thread_state(&mut a, 0x0C); // rcx
    a.call_func(THREAD_MAIN);
    a.raw(&[0xCC]);
    a
}

/// `mov gs:[..], rax` or `rcx`, as the byte for the register says.
fn store_thread_state(a: &mut Asm, register: u8) {
    a.raw(&[0x65, 0x48, 0x89, register, 0x25]);
    a.raw(&THREAD_STATE.to_le_bytes());
}

/// Calls the function at an address the way Windows wants it: `(address, a, b, ..)` with
/// eleven arguments. Those a function does not have do no harm.
pub(crate) const CALL: &str = "__call";
pub(crate) const CALL_WORDS: usize = 12;

fn runtime_call() -> Asm {
    // The first four arguments go into registers, the others above the room for those.
    const ROOM: i32 = 96;
    let mut a = Asm::new();
    a.prologue();
    a.sub_rsp(ROOM);
    a.raw(&[0x48, 0x83, 0xE4, 0xF0]); // and rsp, -16
    for (i, reg) in [Reg::Rcx, Reg::Rdx, Reg::R8, Reg::R9]
        .into_iter()
        .enumerate()
    {
        a.load(reg, 24 + 8 * i as i32);
    }
    for i in 4..CALL_WORDS as i32 - 1 {
        a.load(Reg::Rax, 24 + 8 * i);
        a.store_rsp(8 * i, Reg::Rax);
    }
    a.load(Reg::Rax, 16);
    a.call_reg(Reg::Rax);
    a.epilogue();
    a
}

/// The routine the system calls when a program does what it must not.
const HANDLER: &str = "exception handler";

/// The code of the exception for the end of the stack.
const STACK_OVERFLOW: [u8; 4] = [0xFD, 0x00, 0x00, 0xC0];

/// Process entry: align the stack, call `__begin` with the address of the handler, the
/// entry function, then `__end`, which does not come back.
fn runtime_entry(entry: &str, mapped: Option<(u64, u64)>, threads: bool) -> Asm {
    let mut a = Asm::new();
    a.raw(&[0x48, 0x83, 0xEC, 0x28]); // sub rsp, 40 (aligns to 16, leaves shadow space)
    if threads {
        a.lea_bss(Reg::Rax, 0);
        store_thread_state(&mut a, 0x04); // rax
    }
    map_area(&mut a, mapped);
    a.lea_func(Reg::Rdi, HANDLER);
    a.call_func(BEGIN);
    a.call_func(entry);
    a.call_func(END);
    a.raw(&[0xCC]);
    a
}

/// `handler(exception)` as the system calls it, on what `__begin` has kept free of the
/// stack: goes to `__fault` when the stack is full, and leaves everything else to others.
fn runtime_handler() -> Asm {
    let mut a = Asm::new();
    let pass = a.new_label();
    a.raw(&[0x48, 0x8B, 0x01]); // mov rax, [rcx] (the record of the exception)
    a.raw(&[0x81, 0x38]); // cmp dword [rax], STACK_OVERFLOW
    a.raw(&STACK_OVERFLOW);
    a.jcc(Cc::Ne, pass);
    a.raw(&[0x48, 0x83, 0xE4, 0xF0]); // and rsp, -16
    a.call_func(FAULT);
    a.bind(pass);
    a.raw(&[0x31, 0xC0, 0xC3]); // xor eax, eax (EXCEPTION_CONTINUE_SEARCH); ret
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

fn build_idata(rva: usize, hot: bool) -> Vec<u8> {
    let names_off = iat_off(hot) + table_len(hot);
    let mut names: Vec<u8> = Vec::new();
    let mut name_offs = Vec::new();
    for name in imports(hot) {
        name_offs.push(names_off + names.len());
        names.extend_from_slice(&[0, 0]); // hint
        names.extend_from_slice(name.as_bytes());
        names.push(0);
        if names.len() % 2 == 1 {
            names.push(0);
        }
    }
    let dll_off = names_off + names.len();
    names.extend_from_slice(b"KERNEL32.dll\0");

    let mut w = Vec::new();
    put32(&mut w, (rva + ILT_OFF) as u32); // OriginalFirstThunk
    put32(&mut w, 0); // TimeDateStamp
    put32(&mut w, 0); // ForwarderChain
    put32(&mut w, (rva + dll_off) as u32); // Name
    put32(&mut w, (rva + iat_off(hot)) as u32); // FirstThunk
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

/// The base relocations: where the image holds addresses, in blocks of one page each.
/// `addresses` are places of whole words, in order, from the start of the image.
fn build_reloc(addresses: &[usize], empty: usize) -> Vec<u8> {
    const DIR64: u16 = 10;
    const PER_PAGE: u16 = SECTION_ALIGN as u16 - 1;
    let mut out = Vec::new();
    let mut block = |page: usize, entries: &[u16]| {
        // A block has a length of whole double words; type 0 is a filler.
        let count = align(entries.len().max(1), 2);
        put32(&mut out, page as u32);
        put32(&mut out, (8 + 2 * count) as u32);
        for i in 0..count {
            put16(&mut out, entries.get(i).copied().unwrap_or(0));
        }
    };
    if addresses.is_empty() {
        // Without any block the system would think the image cannot be moved.
        block(empty, &[]);
    }
    for page in addresses.chunk_by(|a, b| a / SECTION_ALIGN == b / SECTION_ALIGN) {
        let entries: Vec<u16> = page
            .iter()
            .map(|at| DIR64 << 12 | (*at as u16 & PER_PAGE))
            .collect();
        block(page[0] / SECTION_ALIGN * SECTION_ALIGN, &entries);
    }
    out
}

/// File offset of `.text`; the headers come before it.
const TEXT_FO: usize = 0x400;

/// Where everything goes for a `.text` of `text_len` bytes and read-only data of
/// `rdata_len` bytes, which holds an address at each of `addresses`, with the PE headers
/// that describe it. A program that is `hot` always lies at the same address.
pub(crate) fn plan(text_len: usize, rdata_len: usize, addresses: &[usize], hot: bool) -> ImagePlan {
    let rdata_rva = align(TEXT_RVA + text_len, SECTION_ALIGN);
    let idata_rva = align(rdata_rva + rdata_len, SECTION_ALIGN);
    let mut tail = build_idata(idata_rva, hot);
    let idata_len = tail.len();
    let bss_rva = align(idata_rva + idata_len, SECTION_ALIGN);
    let reloc_rva = align(bss_rva + BSS_LEN, SECTION_ALIGN);
    let held: Vec<usize> = addresses.iter().map(|at| rdata_rva + at).collect();
    let reloc = build_reloc(&held, rdata_rva);
    let raw = |len: usize| align(len, FILE_ALIGN);
    let (text_raw, rdata_raw, idata_raw) = (raw(text_len), raw(rdata_len), raw(idata_len));
    let size_of_image = align(reloc_rva + reloc.len(), SECTION_ALIGN);
    let text_fo = TEXT_FO;
    let rdata_fo = text_fo + text_raw;
    let idata_fo = rdata_fo + rdata_raw;
    let reloc_fo = idata_fo + idata_raw;
    tail.resize(idata_raw, 0);
    tail.extend_from_slice(&reloc);
    let mut out: Vec<u8> = Vec::with_capacity(text_fo); // DOS header: only "MZ" and the offset of the PE header matter.
    out.extend_from_slice(b"MZ");
    out.resize(0x3C, 0);
    put32(&mut out, 0x40);
    out.resize(0x40, 0);
    out.extend_from_slice(b"PE\0\0");
    // COFF header
    put16(&mut out, 0x8664); // x86-64
    put16(&mut out, 5); // sections
    put32(&mut out, 0);
    put32(&mut out, 0);
    put32(&mut out, 0);
    put16(&mut out, 0xF0); // optional header size
                           // Executable, large address aware, and with nothing that would allow to move it.
    put16(&mut out, if hot { 0x0023 } else { 0x0022 });
    // Optional header (PE32+)
    put16(&mut out, 0x20B);
    out.extend_from_slice(&[14, 0]); // linker version
    put32(&mut out, text_raw as u32); // SizeOfCode
    put32(&mut out, (rdata_raw + idata_raw + raw(reloc.len())) as u32); // SizeOfInitializedData
    put32(&mut out, BSS_LEN as u32); // SizeOfUninitializedData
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
    put32(&mut out, TEXT_FO as u32); // SizeOfHeaders
    put32(&mut out, 0); // checksum
    put16(&mut out, 3); // console subsystem
                        // High-entropy addresses, can be moved, data is not run, terminal server aware.
    put16(&mut out, if hot { 0x8100 } else { 0x8160 });
    put64(&mut out, STACK_BYTES); // stack reserve
    put64(&mut out, 0x1_0000); // stack commit
    put64(&mut out, 0x10_0000); // heap reserve
    put64(&mut out, 0x1000); // heap commit
    put32(&mut out, 0);
    put32(&mut out, 16); // data directories
    let mut dirs = [(0u32, 0u32); 16];
    dirs[1] = (idata_rva as u32, 40); // import table
    if !hot {
        dirs[5] = (reloc_rva as u32, reloc.len() as u32); // base relocations
    }
    dirs[12] = ((idata_rva + iat_off(hot)) as u32, table_len(hot) as u32); // import address table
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
        0x4000_0040,
    );
    // Zeros that the file does not hold: the words the runtime keeps its state in.
    section(
        &mut out,
        b".data\0\0\0",
        BSS_LEN,
        bss_rva,
        0,
        0,
        0xC000_0080,
    );
    section(
        &mut out,
        b".reloc\0\0",
        reloc.len(),
        reloc_rva,
        raw(reloc.len()),
        reloc_fo,
        0x4200_0040,
    );
    out.resize(text_fo, 0);
    ImagePlan {
        headers: out,
        text_fo,
        text_va: TEXT_RVA,
        rdata_fo,
        rdata_va: rdata_rva,
        base: IMAGE_BASE,
        bss_va: bss_rva,
        import_table_va: Some(idata_rva + iat_off(hot)),
        tail_fo: idata_fo,
        tail,
        file_len: reloc_fo + raw(reloc.len()),
    }
}
