# Roadmap after Milestone 2a

Status: in progress (branch `worktree-text-arrays-oracle`). Order follows dependencies, not size.

## Phases
| # | Phase | Verifiable by | Status |
|---|-------|---------------|--------|
| 1 | Structs (2b): by-value structs lowered to scalars | differential vs interpreter, e2e, serve property run, real IDE | done (6,000 differential programs, 21/22 mutants caught + 1 equivalent, real IDE run) |
| 2 | Linker speed (stateless rewrite); stateful incremental link + disk cache evaluated and declined | `serve_bench` numbers, SHA-256 identical exes | done: link 9.6 -> 3.0 ms at 50k fns, build after edit 13.8 -> 6.5 ms |
| 3 | Linux ELF backend | run the produced ELF in WSL Ubuntu (available), same differential programs | done: 9,300 random programs + whole e2e/memory/structs suites on real Linux, 15/15 mutants caught, native Linux-host build/clippy/tests green |
| 4 | Heap + dynamic text/vectors | needs an ownership design decision first | design only |
| 5 | Release tier | needs a dependency decision (LLVM/Cranelift vs own optimizer) | decision |

## Decisions already made (mine, reversible)
- Structs are lowered to scalar locals and out-buffers before codegen. Backends, `Session`
  and any new backend never see a struct. The interpreter oracle keeps native struct
  semantics, so the lowering is tested against an independent model.
- Dotted paths (`p.a.x`) are one identifier token. No new node kind for field read/assign.
- Targets: link.rs is the shared layout/patch driver; pe.rs and lf.rs give a target its runtime stubs and file headers (link::Os). The Windows image is byte-identical to the one before the split.
- Linux binaries are static ELF64 with raw syscalls, no libc; the entry stub raises the soft stack limit to 16 MiB to match the Windows reserve.
- Phase 4 and 5 are not started without the user: heap = ownership model is contested
  architecture; Cranelift/LLVM breaks the zero-dependency rule.

## Acceptance for the whole roadmap
- Existing tests, fmt, clippy `-D warnings` stay green after every phase; files stay < 800 lines.
- Each phase ends with a commit on the feature branch and a mutation check of the new logic.
