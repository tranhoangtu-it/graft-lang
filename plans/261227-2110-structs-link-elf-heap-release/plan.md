# Roadmap after Milestone 2a

Status: in progress (branch `worktree-text-arrays-oracle`). Order follows dependencies, not size.

## Phases
| # | Phase | Verifiable by | Status |
|---|-------|---------------|--------|
| 1 | Structs (2b): by-value structs lowered to scalars | differential vs interpreter, e2e, serve property run, real IDE | done (6,000 differential programs, 21/22 mutants caught + 1 equivalent, real IDE run) |
| 2 | Linker speed (stateless rewrite); stateful incremental link + disk cache evaluated and declined | `serve_bench` numbers, SHA-256 identical exes | done: link 9.6 -> 3.0 ms at 50k fns, build after edit 13.8 -> 6.5 ms |
| 3 | Linux ELF backend | run the produced ELF in WSL Ubuntu (available), same differential programs | done: 9,300 random programs + whole e2e/memory/structs suites on real Linux, 15/15 mutants caught, native Linux-host build/clippy/tests green |
| 4 | Heap + dynamic text/vectors: unique-owner value semantics, `vec` and `string` | differential vs interpreter on both OSes (3,000 programs each, 0 mismatches), `heap_live` counter, ownership error codes E0601-E0608 | done: allocator in `src/prelude.gft` (size classes, 1 MiB chunks, big blocks mapped alone), ownership walk `src/ownership.rs`; mutation check 31/31 caught for vec + ownership, string 26 mutants, 23 caught + 3 equivalent |
| 5 | Release tier: own optimizer, no external dependency | same programs built twice (debug and `--release`) and both compared to the interpreter; `tests/optimize.rs` | partly done: register arguments, constant division by multiplication (older), fold + inline + unreachable-function removal under `graft build --release`, self tail calls as jumps in every build; differential 3,000/3,000 on Windows and on Linux, both tiers each; mutation check on fold/inline/tail logic: 34 mutants, 29 caught (2 only after new tests: literal comparisons at equality, `call * 0`), 5 equivalent. Not built: SSA IR, real register allocation (see Limits) |

## Decisions already made (mine, reversible)
- Structs are lowered to scalar locals and out-buffers before codegen. Backends, `Session`
  and any new backend never see a struct. The interpreter oracle keeps native struct
  semantics, so the lowering is tested against an independent model.
- Dotted paths (`p.a.x`) are one identifier token. No new node kind for field read/assign.
- Targets: link.rs is the shared layout/patch driver; pe.rs and elf.rs give a target its runtime stubs and file headers (link::Os). The Windows image is byte-identical to the one before the split.
- Linux binaries are static ELF64 with raw syscalls, no libc; the entry stub raises the soft stack limit to 16 MiB to match the Windows reserve.
- Heap (user picked "follow the recommendation"): every `vec`/`string` has exactly one owner;
  assignment and passing moves, `&string` is a read-only borrow of a parameter, and `__drop`
  frees at scope end and before returns. No references stored in values, so no lifetimes.
- Release tier (same choice): own optimizer, no LLVM/Cranelift, so the zero-dependency rule holds.
  Inlining makes a function's code depend on its callees, so it runs only in `graft build
  --release`, never in the incremental `serve` path. Tail calls do not have that problem and
  are always on.

## Limits, measured (Windows, min of 5 runs, noisy machine)
- `bench-calls` (small helpers in a hot loop): debug 1965 ms, `--release` 1436 ms (-27%).
- `bench-tail` (`sum_to(300000000, 0)`): 494 ms as a call, 400 ms as a jump with direct parameter
  replacement, 291 ms once the plan weights a self-tail-call function like a loop; the equivalent
  `while` loop takes 334 ms. A 300M-deep tail recursion runs in flat stack in both tiers.
- `bench-fib`, `bench-loop`: no change (nothing to inline). `fib(38)` is ~216 ms; gcc -O0 ~151 ms,
  gcc -O2 ~44 ms. Parity with an optimizing C compiler needs an SSA IR and register allocation,
  which this phase does not build.
- Freeing memory is not observable on Windows beyond "allocation eventually traps"; the
  `heap_live` counter is the evidence there.

## Acceptance for the whole roadmap
- Existing tests, fmt, clippy `-D warnings` stay green after every phase; files stay < 800 lines.
- Each phase ends with a commit on the feature branch and a mutation check of the new logic.
