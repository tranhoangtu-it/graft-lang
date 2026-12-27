//! The Linux target: runtime stubs over raw system calls and the headers of a
//! static ELF64 executable. It links against nothing and imports nothing.
//!
//! Three loadable segments: the headers and `.text` (read, execute), the
//! read-only data on a page of its own (read), and a page of writable zeros for
//! the heap's state. The file and memory layouts match, so an address is the
//! image base plus the file offset.

use crate::asm::{Asm, Cc, Reg, Rt};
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

const SYS_WRITE: u8 = 1;
const SYS_MMAP: u8 = 9;
const SYS_MUNMAP: u8 = 11;
const SYS_EXIT: u8 = 60;
const SYS_GETRLIMIT: u8 = 97;
const SYS_SETRLIMIT: u8 = 160;
const RLIMIT_STACK: u8 = 3;
const STDOUT: u8 = 1;
/// Exit code of a runtime trap, the same as on Windows.
const TRAP_CODE: u8 = 101;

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

/// `map(bytes)`: `mmap` of anonymous read-write pages (zeroed by the kernel). The
/// kernel reports failure as one of the top 4095 values; that traps.
fn runtime_map() -> Asm {
    let mut a = Asm::new();
    let ok = a.new_label();
    a.prologue();
    a.raw(&[0x48, 0x8B, 0x75, 0x10]); // mov rsi, [rbp+16] (bytes)
    a.raw(&[0x31, 0xFF]); // xor edi, edi (any address)
    a.raw(&[0xBA, 0x03, 0, 0, 0]); // mov edx, PROT_READ | PROT_WRITE
    a.raw(&[0x41, 0xBA, 0x22, 0, 0, 0]); // mov r10d, MAP_PRIVATE | MAP_ANONYMOUS
    a.raw(&[0x49, 0xC7, 0xC0, 0xFF, 0xFF, 0xFF, 0xFF]); // mov r8, -1 (no file)
    a.raw(&[0x45, 0x31, 0xC9]); // xor r9d, r9d
    syscall(&mut a, SYS_MMAP);
    a.raw(&[0x48, 0x3D, 0x00, 0xF0, 0xFF, 0xFF]); // cmp rax, -4096
    a.jcc(Cc::B, ok);
    a.call_rt(Rt::Trap);
    a.bind(ok);
    a.epilogue();
    a
}

/// `unmap(address, bytes)`: `munmap`. A call the kernel refuses traps: memory
/// that silently stays mapped would be a leak nothing reports.
fn runtime_unmap() -> Asm {
    let mut a = Asm::new();
    let ok = a.new_label();
    a.prologue();
    a.raw(&[0x48, 0x8B, 0x7D, 0x10]); // mov rdi, [rbp+16] (address)
    a.raw(&[0x48, 0x8B, 0x75, 0x18]); // mov rsi, [rbp+24] (bytes)
    syscall(&mut a, SYS_MUNMAP);
    a.test_rax_rax();
    a.jcc(Cc::E, ok);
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

/// `mov eax, SYS_*; syscall`. The kernel keeps every register but `rax`, `rcx`
/// and `r11`, so the callers below need no saving around it.
fn syscall(a: &mut Asm, number: u8) {
    a.raw(&[0xB8, number, 0, 0, 0]); // mov eax, number
    a.raw(&[0x0F, 0x05]); // syscall
}

/// Process entry: the kernel starts us with a 16-byte aligned stack. Raise the
/// stack limit to what a Windows executable reserves, call `main`, then
/// `exit(0)`.
///
/// The main thread's stack grows on demand up to the soft `RLIMIT_STACK`
/// (usually 8 MiB), and the kernel reads that limit at every fault, so raising
/// it here is enough. Without it, programs that fit the 16 MiB of a Windows
/// build would crash on Linux. The hard limit caps the raise; if it is lower,
/// the stack is simply as large as the system allows.
fn runtime_entry() -> Asm {
    let mut a = Asm::new();
    let enough = a.new_label();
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
    a.call_func("main");
    a.raw(&[0x31, 0xFF]); // xor edi, edi
    syscall(&mut a, SYS_EXIT);
    a.raw(&[0xCC]);
    a
}

/// Runtime trap: `exit(101)`.
fn runtime_trap() -> Asm {
    let mut a = Asm::new();
    a.raw(&[0xBF, TRAP_CODE, 0, 0, 0]); // mov edi, TRAP_CODE
    syscall(&mut a, SYS_EXIT);
    a.raw(&[0xCC]);
    a
}

/// `print(i64)`: formats the argument at `[rbp+16]` as decimal plus newline and
/// writes it to stdout in one `write`, which is atomic at this size.
///
/// Frame below rsp: the digit buffer is filled from its end at `[rsp+79]`.
fn runtime_print() -> Asm {
    let mut a = Asm::new();
    let positive = a.new_label();
    let digits = a.new_label();
    let no_sign = a.new_label();
    a.prologue();
    a.raw(&[0x48, 0x83, 0xEC, 0x60]); // sub rsp, 96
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
    a.raw(&[0x48, 0x89, 0xF2]); // mov rdx, rsi
    a.raw(&[0x48, 0x29, 0xFA]); // sub rdx, rdi
    a.raw(&[0x48, 0xFF, 0xC2]); // inc rdx (length)
    a.raw(&[0x48, 0x89, 0xFE]); // mov rsi, rdi (buffer)
    a.raw(&[0xBF, STDOUT, 0, 0, 0]); // mov edi, STDOUT
    syscall(&mut a, SYS_WRITE);
    a.epilogue();
    a
}

/// `print_text(text)`: writes the bytes of the text object whose address is at
/// `[rbp+16]` to stdout, with no newline added. A long text may need more than
/// one `write` (a full pipe, a signal), so it loops until everything is out or
/// the call fails.
fn runtime_print_text() -> Asm {
    let mut a = Asm::new();
    let again = a.new_label();
    let done = a.new_label();
    a.prologue();
    a.raw(&[0x48, 0x8B, 0x75, 0x10]); // mov rsi, [rbp+16]
    a.raw(&[0x48, 0x8B, 0x16]); // mov rdx, [rsi] (length)
    a.raw(&[0x48, 0x8D, 0x76, 0x08]); // lea rsi, [rsi+8] (the bytes)
    a.bind(again);
    a.raw(&[0x48, 0x85, 0xD2]); // test rdx, rdx
    a.jcc(Cc::E, done);
    a.raw(&[0xBF, STDOUT, 0, 0, 0]); // mov edi, STDOUT
    syscall(&mut a, SYS_WRITE);
    a.test_rax_rax();
    a.jcc(Cc::Le, done);
    a.raw(&[0x48, 0x01, 0xC6]); // add rsi, rax
    a.raw(&[0x48, 0x29, 0xC2]); // sub rdx, rax
    a.jmp(again);
    a.bind(done);
    a.epilogue();
    a
}

/// Where everything goes for a `.text` of `text_len` bytes and read-only data of
/// `rdata_len` bytes, with the ELF header and program headers that load it.
pub(crate) fn plan(text_len: usize, rdata_len: usize) -> ImagePlan {
    let text_end = TEXT_FO + text_len;
    let rdata_fo = align(text_end, PAGE);
    let bss_fo = align(rdata_fo + rdata_len, PAGE);
    let file_len = bss_fo + BSS_LEN;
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
        |h: &mut Vec<u8>, kind: u32, flags: u32, offset: usize, len: usize, align: u64| {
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
            put64(h, len as u64); // size in the file
            put64(h, len as u64); // size in memory
            put64(h, align);
        };
    segment(&mut h, PT_LOAD, PF_R | PF_X, 0, text_end, PAGE as u64);
    segment(&mut h, PT_LOAD, PF_R, rdata_fo, rdata_len, PAGE as u64);
    segment(&mut h, PT_LOAD, PF_R | PF_W, bss_fo, BSS_LEN, PAGE as u64);
    segment(&mut h, PT_GNU_STACK, PF_R | PF_W, 0, 0, 16);
    h.resize(TEXT_FO, 0);

    ImagePlan {
        headers: h,
        text_fo: TEXT_FO,
        text_va: IMAGE_BASE + TEXT_FO,
        rdata_fo,
        rdata_va: IMAGE_BASE + rdata_fo,
        bss_va: IMAGE_BASE + bss_fo,
        import_table_va: None,
        tail_fo: file_len,
        tail: Vec::new(),
        file_len,
    }
}
