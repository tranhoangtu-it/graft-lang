//! The Linux target: the entry of the process, one stub for system calls, and the
//! headers of a static ELF64 executable. It links against nothing and imports
//! nothing. What the runtime does with the system is written in Graft, in
//! `prelude/linux.gft`.
//!
//! Three loadable segments: the headers and `.text` (read, execute), the
//! read-only data on a page of its own (read), and a page of writable zeros for
//! the heap's state. The file and memory layouts match, so an address is the
//! start of the image plus the file offset.
//!
//! The system puts the image at a random place, which makes it harder to use a mistake
//! in a program for an attack. Nobody else writes the addresses the read-only data
//! holds then, so `__begin` does, and takes the right to write away afterwards.

use crate::asm::{Asm, Cc, Mem, Reg, Target};
use crate::link::{
    align, map_area, put16, put32, put64, ImagePlan, Runtime, BEGIN, BSS_LEN, END, FAULT,
    STACK_BYTES, START_THREAD, THREAD_MAIN,
};

const PAGE: usize = 0x1000;
/// File offset of `.text`: the ELF header and four program headers come first.
const TEXT_FO: usize = 0x120;

const ELF_HEADER_LEN: usize = 64;
const PROGRAM_HEADER_LEN: usize = 56;
const PROGRAM_HEADERS: usize = 4;

const PT_LOAD: u32 = 1;
const PT_GNU_STACK: u32 = 0x6474_e551;
const PF_X: u32 = 1;
const PF_W: u32 = 2;
const PF_R: u32 = 4;

const SYS_GETRLIMIT: u8 = 97;
const SYS_SETRLIMIT: u8 = 160;
const RLIMIT_STACK: u8 = 3;
/// Where the initial stack pointer is kept among the runtime's state words: the
/// arguments of the program are found from there.
const START_STACK: i32 = 280;

/// Where a program lies that gets other code while it runs. Any other one goes where the
/// system likes.
const HOT_BASE: usize = 0x1_4000_0000;

/// The word in the state of a thread that holds the address of that state. The register `fs`
/// of the thread leads to the state, and only a word there can be read by it.
pub(crate) const THREAD_STATE: u32 = 232;

/// `mapped` says where a program that gets other code while it runs finds it, and how much
/// room there is.
pub(crate) fn runtime(entry: &str, mapped: Option<(u64, u64)>, threads: bool) -> Runtime {
    let mut called = vec![(HANDLER, runtime_handler()), (RETURN, runtime_return())];
    if threads {
        called.push((START_THREAD, runtime_start_thread()));
    }
    Runtime {
        entry: runtime_entry(entry, mapped, threads),
        system: runtime_system(),
        heap: runtime_heap(),
        called,
    }
}

const SYS_CLONE: u8 = 56;
const SYS_ARCH_PRCTL: u8 = 158;
const ARCH_SET_FS: u32 = 0x1002;

/// `start_thread(flags, stack, number, state, 0)`: a thread that starts with an empty stack
/// below the address `stack` and finds its state of the runtime at `state`. The system writes
/// its number to the address `number` and a zero when it is gone. Gives the number, or a
/// negative error number.
fn runtime_start_thread() -> Asm {
    let mut a = Asm::new();
    let old = a.new_label();
    a.prologue();
    a.load(Reg::Rdi, 16);
    a.load(Reg::Rsi, 24);
    a.load(Reg::Rdx, 32);
    a.raw(&[0x49, 0x89, 0xD2]); // mov r10, rdx
    a.load(Reg::R8, 40);
    syscall(&mut a, SYS_CLONE);
    a.test_rax_rax();
    a.jcc(Cc::Ne, old);
    // The new thread, which nothing leads back from.
    a.raw(&[0x31, 0xED]); // xor ebp, ebp
    a.call_func(THREAD_MAIN);
    a.raw(&[0xCC]);
    a.bind(old);
    a.epilogue();
    a
}

/// The routines the system calls for a signal and goes to afterwards.
const HANDLER: &str = "signal handler";
const RETURN: &str = "end of a signal";

const SYS_RT_SIGRETURN: u8 = 15;

/// `handler(signal, info, context)` as the system calls it, on a stack of its own: hands
/// `__fault` the address that could not be reached and the stack pointer of the program.
fn runtime_handler() -> Asm {
    let mut a = Asm::new();
    a.raw(&[0x48, 0x8B, 0x7E, 0x10]); // mov rdi, [rsi+16] (si_addr)
    a.raw(&[0x48, 0x8B, 0xB2, 0xA0, 0, 0, 0]); // mov rsi, [rdx+160] (rsp in the context)
    a.raw(&[0x48, 0x83, 0xEC, 0x08]); // sub rsp, 8
    a.call_func(FAULT);
    a.raw(&[0x48, 0x83, 0xC4, 0x08]); // add rsp, 8
    a.raw(&[0xC3]); // ret
    a
}

fn runtime_return() -> Asm {
    let mut a = Asm::new();
    syscall(&mut a, SYS_RT_SIGRETURN);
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

/// `mov eax, SYS_*; syscall`. The kernel keeps every register but `rax`, `rcx`
/// and `r11`, so the callers below need no saving around it.
fn syscall(a: &mut Asm, number: u8) {
    a.raw(&[0xB8, number, 0, 0, 0]); // mov eax, number
    a.raw(&[0x0F, 0x05]); // syscall
}

/// Process entry: the kernel starts us with a 16-byte aligned stack. Raise the
/// stack limit to what a Windows executable reserves, call `__begin`, the entry
/// function, then `__end`, which does not come back.
///
/// The main thread's stack grows on demand up to the soft `RLIMIT_STACK`
/// (usually 8 MiB), and the kernel reads that limit at every fault, so raising
/// it here is enough. Without it, programs that fit the stack of a Windows
/// build would crash on Linux. The hard limit caps the raise; if it is lower,
/// the stack is simply as large as the system allows.
fn runtime_entry(entry: &str, mapped: Option<(u64, u64)>, threads: bool) -> Asm {
    let mut a = Asm::new();
    let enough = a.new_label();
    a.raw(&[0x48, 0x89, 0xE1]); // mov rcx, rsp
    a.lea_bss(Reg::Rax, 0);
    a.store_mem(Mem::at(Reg::Rax, START_STACK), Reg::Rcx);
    a.raw(&[0x48, 0x83, 0xEC, 0x10]); // sub rsp, 16 (room for struct rlimit)
    a.raw(&[0xBF, RLIMIT_STACK, 0, 0, 0]); // mov edi, RLIMIT_STACK
    a.raw(&[0x48, 0x89, 0xE6]); // mov rsi, rsp
    syscall(&mut a, SYS_GETRLIMIT);
    a.raw(&[0x48, 0x8B, 0x04, 0x24]); // mov rax, [rsp] (soft limit)
    a.raw(&[0xB9]); // mov ecx, STACK_BYTES
    a.raw(&(STACK_BYTES as u32).to_le_bytes());
    a.raw(&[0x48, 0x39, 0xC8]); // cmp rax, rcx
    a.jcc(Cc::Ae, enough); // already large enough, or unlimited
    a.raw(&[0x48, 0x8B, 0x44, 0x24, 0x08]); // mov rax, [rsp+8] (hard limit)
    a.raw(&[0x48, 0x39, 0xC8]); // cmp rax, rcx
    a.raw(&[0x48, 0x0F, 0x42, 0xC8]); // cmovb rcx, rax (never above the hard limit)
    a.raw(&[0x48, 0x89, 0x0C, 0x24]); // mov [rsp], rcx
    a.raw(&[0xBF, RLIMIT_STACK, 0, 0, 0]); // mov edi, RLIMIT_STACK
    a.raw(&[0x48, 0x89, 0xE6]); // mov rsi, rsp
    syscall(&mut a, SYS_SETRLIMIT);
    a.bind(enough);
    a.raw(&[0x48, 0x83, 0xC4, 0x10]); // add rsp, 16
    if threads {
        a.lea_bss(Reg::Rsi, 0);
        a.store_mem(Mem::at(Reg::Rsi, THREAD_STATE as i32), Reg::Rsi);
        a.raw(&[0xBF]); // mov edi, ARCH_SET_FS
        a.raw(&ARCH_SET_FS.to_le_bytes());
        syscall(&mut a, SYS_ARCH_PRCTL);
    }
    map_area(&mut a, mapped);
    a.lea_func(Reg::Rdi, HANDLER);
    a.lea_func(Reg::Rsi, RETURN);
    a.lea_target(Reg::R8, Target::Image);
    a.lea_target(Reg::R9, Target::Addresses);
    a.call_func(BEGIN);
    a.call_func(entry);
    a.call_func(END);
    a.raw(&[0xCC]);
    a
}

/// `system(number, a, b, c, d, e, f, g)`: a system call, which has at most six
/// arguments. The answer is the kernel's, negative for an error.
fn runtime_system() -> Asm {
    let mut a = Asm::new();
    a.prologue();
    a.load(Reg::Rdi, 24);
    a.load(Reg::Rsi, 32);
    a.load(Reg::Rdx, 40);
    a.raw(&[0x4C, 0x8B, 0x55, 0x30]); // mov r10, [rbp+48]
    a.load(Reg::R8, 56);
    a.load(Reg::R9, 64);
    a.load(Reg::Rax, 16);
    a.raw(&[0x0F, 0x05]); // syscall
    a.epilogue();
    a
}

/// Words in the list for `__begin` before the places of the addresses.
const LIST_HEAD: usize = 3;

/// The bytes of the list for `count` addresses.
pub(crate) fn address_list_len(count: usize) -> usize {
    8 * (LIST_HEAD + count)
}

/// Appends the list `__begin` reads: how many words of the read-only data hold addresses,
/// where that data starts and how long it is, and the place of each word. `addresses`
/// count from the start of the data, what is written from the start of the image.
pub(crate) fn put_address_list(
    out: &mut Vec<u8>,
    rdata_va: usize,
    rdata_len: usize,
    addresses: &[usize],
) {
    for word in [addresses.len(), rdata_va, rdata_len] {
        put64(out, word as u64);
    }
    for at in addresses {
        put64(out, (rdata_va + at) as u64);
    }
}

/// Where everything goes for a `.text` of `text_len` bytes and read-only data of
/// `rdata_len` bytes, with the ELF header and program headers that load it.
/// `has_addresses` says that `__begin` has to write to the data first. A program that is
/// `hot` always lies at the same address.
pub(crate) fn plan(text_len: usize, rdata_len: usize, has_addresses: bool, hot: bool) -> ImagePlan {
    let base = if hot { HOT_BASE } else { 0 };
    let text_end = TEXT_FO + text_len;
    let rdata_fo = align(text_end, PAGE);
    let bss_fo = align(rdata_fo + rdata_len, PAGE);
    // The writable words start out zero, so the file does not hold them.
    let file_len = rdata_fo + rdata_len;

    let mut h: Vec<u8> = Vec::with_capacity(TEXT_FO);
    h.extend_from_slice(&[0x7F, b'E', b'L', b'F', 2, 1, 1, 0]); // 64-bit, little endian, v1
    h.resize(16, 0);
    // ET_DYN can be anywhere, ET_EXEC is where it says.
    put16(&mut h, if hot { 2 } else { 3 });
    put16(&mut h, 0x3E); // x86-64
    put32(&mut h, 1);
    put64(&mut h, (base + TEXT_FO) as u64); // entry
    put64(&mut h, ELF_HEADER_LEN as u64); // program headers follow the ELF header
    put64(&mut h, 0); // no section headers
    put32(&mut h, 0);
    put16(&mut h, ELF_HEADER_LEN as u16);
    put16(&mut h, PROGRAM_HEADER_LEN as u16);
    put16(&mut h, PROGRAM_HEADERS as u16);
    put16(&mut h, 0);
    put16(&mut h, 0);
    put16(&mut h, 0);

    let segment =
        |h: &mut Vec<u8>, kind: u32, flags: u32, offset: usize, len: [usize; 2], align: u64| {
            put32(h, kind);
            put32(h, flags);
            put64(h, offset as u64);
            put64(h, (base + offset) as u64); // virtual address
            put64(h, (base + offset) as u64); // physical address
            put64(h, len[0] as u64); // size in the file
            put64(h, len[1] as u64); // size in memory
            put64(h, align);
        };
    segment(&mut h, PT_LOAD, PF_R | PF_X, 0, [text_end; 2], PAGE as u64);
    let rights = if has_addresses { PF_R | PF_W } else { PF_R };
    segment(
        &mut h,
        PT_LOAD,
        rights,
        rdata_fo,
        [rdata_len; 2],
        PAGE as u64,
    );
    segment(
        &mut h,
        PT_LOAD,
        PF_R | PF_W,
        bss_fo,
        [0, BSS_LEN],
        PAGE as u64,
    );
    segment(&mut h, PT_GNU_STACK, PF_R | PF_W, 0, [0; 2], 16);
    h.resize(TEXT_FO, 0);

    ImagePlan {
        headers: h,
        text_fo: TEXT_FO,
        text_va: TEXT_FO,
        rdata_fo,
        rdata_va: rdata_fo,
        base: base as u64,
        bss_va: bss_fo,
        import_table_va: None,
        tail_fo: file_len,
        tail: Vec::new(),
        file_len,
        foreign: Vec::new(),
    }
}
