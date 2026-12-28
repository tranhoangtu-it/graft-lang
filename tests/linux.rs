//! The Linux backend: the ELF headers are well formed, and real Linux programs
//! (through WSL on Windows) print and exit exactly like the reference
//! interpreter says. Tests that need to run a program skip themselves when this
//! machine has no Linux shell, unless `GRAFT_REQUIRE_LINUX` is set.

mod common;

use std::sync::atomic::{AtomicU64, Ordering};

use common::{compile_for, compile_release_for, interp, linux, project_from, random_program, Ran};
use graft::link::Os;

fn elf(src: &str) -> Vec<u8> {
    compile_for(Os::Linux, src).expect("program compiles")
}

fn u16_at(b: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([b[at], b[at + 1]]))
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}

fn u64_at(b: &[u8], at: usize) -> usize {
    usize::try_from(u64::from_le_bytes(
        b[at..at + 8].try_into().expect("8 bytes"),
    ))
    .expect("fits in usize")
}

struct Segment {
    kind: u32,
    flags: u32,
    offset: usize,
    vaddr: usize,
    file_size: usize,
    mem_size: usize,
    align: usize,
}

fn segments(image: &[u8]) -> Vec<Segment> {
    let phoff = u64_at(image, 32);
    let phentsize = u16_at(image, 54);
    (0..u16_at(image, 56))
        .map(|i| {
            let at = phoff + i * phentsize;
            Segment {
                kind: u32_at(image, at),
                flags: u32_at(image, at + 4),
                offset: u64_at(image, at + 8),
                vaddr: u64_at(image, at + 16),
                file_size: u64_at(image, at + 32),
                mem_size: u64_at(image, at + 40),
                align: u64_at(image, at + 48),
            }
        })
        .collect()
}

const GREETING: &str = "fn main() uses io {\n    print_text(\"hello, loader\\n\");\n}\n";

#[test]
fn the_elf_header_names_a_static_x86_64_executable() {
    let image = elf(GREETING);
    assert_eq!(&image[..4], b"\x7fELF");
    assert_eq!(image[4], 2, "64-bit");
    assert_eq!(image[5], 1, "little endian");
    assert_eq!(u16_at(&image, 16), 3, "ET_DYN: it can lie anywhere");
    assert_eq!(u16_at(&image, 18), 0x3E, "x86-64");
    assert_eq!(u16_at(&image, 56), 4, "three loads and the stack note");
    let entry = u64_at(&image, 24);
    let first = &segments(&image)[0];
    assert!(
        (first.vaddr..first.vaddr + first.file_size).contains(&entry),
        "the entry point lies inside the code segment"
    );
    let entry_offset = entry - first.vaddr + first.offset;
    assert_eq!(
        &image[entry_offset..entry_offset + 3],
        &[0x48, 0x89, 0xE1],
        "execution starts at the runtime entry stub"
    );
}

#[test]
fn addresses_in_the_data_are_right_wherever_the_image_lies() {
    let src = "const NAMES: vec<string> = [\"one\", \"two\", \"three\"];\n\
        fn main() uses io {\n    print(NAMES);\n    print(NAMES[2]);\n}\n";
    let image = elf(src);
    let data = &segments(&image)[1];
    assert_eq!(data.flags, 6, "written to once, before `main`");
    if skip_without_linux() {
        return;
    }
    let want = "[\"one\", \"two\", \"three\"]\nthree\n".to_string();
    assert_eq!(run_linux(src), (want, 0));
    // The first line of the map of its memory tells where the image is.
    let place = "fn main() uses io {\n\
        print(lines(read_file(\"/proc/self/maps\").unwrap())[0]);\n}\n";
    let places: Vec<String> = (0..4).map(|_| run_linux(place).0).collect();
    assert!(
        places.iter().any(|p| *p != places[0]),
        "always at {places:?}"
    );
}

#[test]
fn the_segments_are_loadable_and_do_not_overlap() {
    let image = elf(GREETING);
    let segs = segments(&image);
    let loads: Vec<&Segment> = segs.iter().filter(|s| s.kind == 1).collect();
    assert_eq!(loads.len(), 3);
    for s in &loads {
        assert_eq!(
            s.offset % s.align,
            s.vaddr % s.align,
            "file offset and address agree modulo the page, or the kernel cannot map it"
        );
        assert!(s.file_size <= s.mem_size, "a segment may end in zeros");
        assert!(
            s.file_size == 0 || s.offset + s.file_size <= image.len(),
            "inside the file"
        );
    }
    let (code, data, heap) = (loads[0], loads[1], loads[2]);
    assert_eq!(code.flags, 5, "code is read + execute, never writable");
    assert_eq!(data.flags, 4, "data is read-only");
    assert_eq!(
        heap.flags, 6,
        "the runtime's words are read + write, never executable"
    );
    for (before, after) in [(code, data), (data, heap)] {
        assert!(
            (before.vaddr + before.mem_size).div_ceil(0x1000) <= after.vaddr / 0x1000,
            "no page is shared between segments with different permissions"
        );
    }
    assert_eq!(
        (heap.file_size, heap.mem_size),
        (0, 4096),
        "the runtime's words start out zero, so the file does not hold them"
    );
    assert_eq!(
        image.len(),
        data.offset + data.file_size,
        "nothing trails the read-only data"
    );
    let literal = b"hello, loader\n";
    assert!(
        image[data.offset..]
            .windows(literal.len())
            .any(|w| w == literal),
        "the text literal lives in the read-only segment"
    );
    let stack_note = segs
        .iter()
        .find(|s| s.kind == 0x6474_e551)
        .expect("stack note");
    assert_eq!(stack_note.flags & 1, 0, "the stack is not executable");
}

#[test]
fn a_program_without_text_still_gets_a_data_segment() {
    let image = elf("fn main() uses io {\n    print(1);\n}\n");
    let segs = segments(&image);
    let data = segs
        .iter()
        .filter(|s| s.kind == 1)
        .nth(1)
        .expect("data load");
    assert!(data.file_size >= 8, "a segment is never empty");
    assert!(data.offset + data.file_size <= image.len());
}

fn skip_without_linux() -> bool {
    if linux::available() {
        return false;
    }
    eprintln!("skipped: no Linux shell on this machine");
    true
}

fn run_linux(src: &str) -> (String, i32) {
    linux::run_one(&elf(src))
}

#[test]
fn samples_print_what_the_interpreter_says() {
    if skip_without_linux() {
        return;
    }
    for name in ["fib", "arrays", "structs"] {
        let path = format!("{}/samples/{name}.gft", env!("CARGO_MANIFEST_DIR"));
        let src = std::fs::read_to_string(&path).expect("sample");
        let proj = project_from(&src).expect("sample parses");
        let want = interp::interpret(&proj.items).expect("sample is quick to interpret");
        assert_eq!(run_linux(&src), want, "{name}");
    }
}

#[test]
fn printing_covers_the_extremes_of_i64() {
    if skip_without_linux() {
        return;
    }
    let src = "fn main() uses io {\n\
        print(-9223372036854775808);\n\
        print(9223372036854775807);\n\
        print(0);\n\
        print(-1);\n\
        print(10);\n\
        }\n";
    assert_eq!(
        run_linux(src),
        (
            "-9223372036854775808\n9223372036854775807\n0\n-1\n10\n".to_string(),
            0
        )
    );
}

#[test]
fn a_division_by_zero_exits_with_101_after_the_earlier_output() {
    if skip_without_linux() {
        return;
    }
    let src = "fn main() uses io {\n    let z: i64 = 0;\n    print(1);\n    print(5 / z);\n    print(2);\n}\n";
    assert_eq!(run_linux(src), ("1\n".to_string(), 101));
}

#[test]
fn the_longest_allowed_text_is_written_whole() {
    if skip_without_linux() {
        return;
    }
    let longest = graft::lexer::MAX_TEXT_BYTES;
    let text = "xyz".repeat(longest / 3);
    let src = format!("fn main() uses io {{\n    print_text(\"{text}\");\n    print(7);\n}}\n");
    let (out, code) = run_linux(&src);
    assert_eq!(code, 0);
    assert!(out.starts_with(&text), "the text comes out byte for byte");
    assert_eq!(
        &out[text.len()..],
        "7\n",
        "and nothing is added or lost after it"
    );
}

#[test]
fn a_stack_between_the_linux_default_and_the_windows_reserve_is_available() {
    if skip_without_linux() {
        return;
    }
    // 101 frames of 512 KiB: 50.5 MiB, more than the usual 8 MiB limit but within
    // the 64 MiB a Windows build reserves, which the entry stub raises it to.
    let lets: String = (0..16)
        .map(|i| format!("    let mut b{i} = [{i}; 4096];\n"))
        .collect();
    let src = format!(
        "fn heavy(depth: i64) -> i64 {{\n{lets}    b15[4095] = depth;\n    if depth > 0 {{ return heavy(depth - 1) + b0[0] + b15[4095]; }}\n    return b7[100] + b15[4095];\n}}\n\
         fn main() uses io {{\n    print(heavy(100));\n}}\n"
    );
    let (out, code) = run_linux(&src);
    assert_eq!(code, 0, "exit code (139 means the stack ran out)");
    assert_eq!(out, format!("{}\n", 7 + (1..=100).sum::<i64>()));
}

/// A random program the checker accepts and the interpreter finishes: its
/// source, the output the interpreter expects and the Linux image to run.
struct Prepared {
    seed: u64,
    src: String,
    want: Ran,
    image: Vec<u8>,
    /// The same program built with the release tier's rewrites.
    release_image: Vec<u8>,
}

fn prepare(seed: u64) -> Option<Prepared> {
    let src = random_program::program(seed);
    let proj = project_from(&src).unwrap_or_else(|d| panic!("seed {seed}: {}", d.to_human()));
    let diags = graft::check::check_project(&proj);
    assert!(diags.is_empty(), "seed {seed}: {}", diags[0].to_human());
    let want = interp::interpret_full(&proj.items)?;
    let image = compile_for(Os::Linux, &src).unwrap_or_else(|_| panic!("seed {seed} compiles"));
    let release_image = compile_release_for(Os::Linux, &src)
        .unwrap_or_else(|_| panic!("seed {seed} compiles in release"));
    Some(Prepared {
        seed,
        src,
        want,
        image,
        release_image,
    })
}

#[test]
fn random_programs_match_the_interpreter_on_linux() {
    if skip_without_linux() {
        return;
    }
    let cases: u64 = std::env::var("GRAFT_FUZZ_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    let first: u64 = std::env::var("GRAFT_FUZZ_FIRST_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let next = AtomicU64::new(0);
    let mut prepared: Vec<_> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..8)
            .map(|_| {
                let work = || {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= cases {
                            return mine;
                        }
                        mine.extend(prepare(first + i));
                    }
                };
                // The interpreter calls itself wherever the program does.
                std::thread::Builder::new()
                    .stack_size(256 << 20)
                    .spawn_scoped(s, work)
                    .expect("spawn big-stack thread")
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("worker"))
            .collect()
    });
    prepared.sort_by_key(|p| p.seed);
    assert!(
        prepared.len() as u64 * 10 >= cases * 7,
        "too many programs were too slow to interpret to mean anything"
    );

    let mut mismatches = Vec::new();
    let mut trapped = 0;
    for chunk in prepared.chunks(150) {
        let images: Vec<Vec<u8>> = chunk.iter().map(|p| p.image.clone()).collect();
        let release_images: Vec<Vec<u8>> = chunk.iter().map(|p| p.release_image.clone()).collect();
        let results = linux::run_all_full(&images, None);
        let release_results = linux::run_all_full(&release_images, None);
        for ((p, got), release) in chunk.iter().zip(results).zip(release_results) {
            trapped += u64::from(p.want.code == 101);
            let release_agrees = release.same_but_place(&p.want);
            for (tier, agrees, got) in [
                ("debug", got == p.want, got),
                ("release", release_agrees, release),
            ] {
                if !agrees {
                    mismatches.push(format!(
                        "seed {}: the {tier} build on Linux gave {got:?} but the interpreter says {:?}\n{}",
                        p.seed, p.want, p.src
                    ));
                }
            }
        }
    }
    println!(
        "linux differential: {} compared, {} ended in a trap",
        prepared.len(),
        trapped
    );
    assert!(
        mismatches.is_empty(),
        "{} of {} programs disagree; first:\n{}",
        mismatches.len(),
        prepared.len(),
        mismatches[0]
    );
}

const FILL_AND_SUM: &str = "fn fill(n: i64) -> vec<i64> {\n\
    let mut v: vec<i64> = [];\n\
    let mut i = 0;\n\
    while i < n { push(&mut v, i); i = i + 1; }\n\
    return v;\n\
}\n";

/// The heap's own counter cannot show that memory goes back to the system, so
/// these runs cap the address space: a program that leaked would not fit.
#[test]
fn freed_memory_goes_back_and_a_leak_would_not_fit() {
    if skip_without_linux() {
        return;
    }
    let big_rounds = format!(
        "{FILL_AND_SUM}fn main() uses io {{\n\
            let mut total = 0;\n\
            let mut i = 0;\n\
            while i < 400 {{\n\
                let v = fill(100000);\n\
                total = total + v[99999];\n\
                i = i + 1;\n\
            }}\n\
            print(total);\n\
        }}\n"
    );
    // 400 rounds of 800 KB would be 320 MB if nothing were unmapped.
    let (text, code) = linux::run_one_limited(&elf(&big_rounds), 64 * 1024);
    assert_eq!(
        (text.as_str(), code),
        ("39999600\n", 0),
        "big blocks are unmapped"
    );

    let small_rounds = format!(
        "{FILL_AND_SUM}fn main() uses io {{\n\
            let mut total = 0;\n\
            let mut i = 0;\n\
            while i < 200000 {{\n\
                let a = fill(8);\n\
                let b = fill(8);\n\
                let c = fill(8);\n\
                total = total + a[7] + b[6] + c[5];\n\
                i = i + 1;\n\
            }}\n\
            print(total);\n\
        }}\n"
    );
    // 200,000 rounds of six blocks each would be far over the cap without reuse.
    let (text, code) = linux::run_one_limited(&elf(&small_rounds), 16 * 1024);
    assert_eq!(
        (text.as_str(), code),
        ("3600000\n", 0),
        "small blocks are reused"
    );
}

#[test]
fn running_out_of_memory_is_a_trap_not_a_crash() {
    if skip_without_linux() {
        return;
    }
    let src = format!(
        "{FILL_AND_SUM}fn main() uses io {{\n\
            print(1);\n\
            let v = fill(50000000);\n\
            print(len(v));\n\
        }}\n"
    );
    // 50 million elements need 400 MB, far above the cap.
    let (text, code) = linux::run_one_limited(&elf(&src), 64 * 1024);
    assert_eq!((text.as_str(), code), ("1\n", 101));
}
