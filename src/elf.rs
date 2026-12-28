//! The Linux target: the entry of the process, one stub for system calls, and the
//! headers of a static ELF64 executable. It links against nothing and imports
//! nothing. What the runtime does with the system is written in Graft, in
//! `prelude/linux.gft`.
//!
//! Three loadable segments: the headers and `.text` (read, execute), the
//! read-only data on a page of its own (read), and a page of writable zeros for
//! the heap's state. The file and memory layouts match, so an address is the
//! image base plus the file offset.

use crate::asm::{Asm, Cc, Mem, Reg};
use crate::link::{align, put16, put32, put64, ImagePlan, Runtime, BSS_LEN};

const IMAGE_BASE: usize = 0x40_0000;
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

pub(crate) fn runtime(entry: &str) -> Runtime {
    Runtime {
        entry: runtime_entry(entry),
        system: runtime_system(),
        heap: runtime_heap(),
    }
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
/// stack limit to what a Windows executable reserves, call the entry function,
/// then `__end`, which does not come back.
///
/// The main thread's stack grows on demand up to the soft `RLIMIT_STACK`
/// (usually 8 MiB), and the kernel reads that limit at every fault, so raising
/// it here is enough. Without it, programs that fit the 16 MiB of a Windows
/// build would crash on Linux. The hard limit caps the raise; if it is lower,
/// the stack is simply as large as the system allows.
fn runtime_entry(entry: &str) -> Asm {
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
    a.raw(&[0xB9, 0x00, 0x00, 0x00, 0x01]); // mov ecx, STACK_BYTES (16 MiB)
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
    a.call_func(entry);
    a.call_func("__end");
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

/// Where everything goes for a `.text` of `text_len` bytes and read-only data of
/// `rdata_len` bytes, with the ELF header and program headers that load it.
pub(crate) fn plan(text_len: usize, rdata_len: usize) -> ImagePlan {
    let text_end = TEXT_FO + text_len;
    let rdata_fo = align(text_end, PAGE);
    let bss_fo = align(rdata_fo + rdata_len, PAGE);
    // The writable words start out zero, so the file does not hold them.
    let file_len = rdata_fo + rdata_len;
    let entry = IMAGE_BASE + TEXT_FO;

    let mut h: Vec<u8> = Vec::with_capacity(TEXT_FO);
    h.extend_from_slice(&[0x7F, b'E', b'L', b'F', 2, 1, 1, 0]); // 64-bit, little endian, v1
    h.resize(16, 0);
    put16(&mut h, 2); // ET_EXEC
    put16(&mut h, 0x3E); // x86-64
    put32(&mut h, 1);
    put64(&mut h, entry as u64);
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
            let addr = if kind == PT_LOAD {
                IMAGE_BASE + offset
            } else {
                0
            };
            put64(h, addr as u64); // virtual address
            put64(h, addr as u64); // physical address
            put64(h, len[0] as u64); // size in the file
            put64(h, len[1] as u64); // size in memory
            put64(h, align);
        };
    segment(&mut h, PT_LOAD, PF_R | PF_X, 0, [text_end; 2], PAGE as u64);
    segment(&mut h, PT_LOAD, PF_R, rdata_fo, [rdata_len; 2], PAGE as u64);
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
        text_va: IMAGE_BASE + TEXT_FO,
        rdata_fo,
        rdata_va: IMAGE_BASE + rdata_fo,
        base: 0,
        bss_va: IMAGE_BASE + bss_fo,
        import_table_va: None,
        tail_fo: file_len,
        tail: Vec::new(),
        file_len,
    }
}
