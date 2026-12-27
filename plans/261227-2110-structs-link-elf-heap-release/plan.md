# Roadmap after Milestone 2a

Status: in progress (branch `worktree-text-arrays-oracle`). Order follows dependencies, not size.

## Phases
| # | Phase | Verifiable by | Status |
|---|-------|---------------|--------|
| 1 | Structs (2b): by-value structs lowered to scalars | differential vs interpreter, e2e, serve property run, real IDE | done (6,000 differential programs, 21/22 mutants caught + 1 equivalent, real IDE run) |
| 2 | Incremental link + on-disk cache | `serve_bench` numbers, byte-identical exe vs full link | todo |
| 3 | Linux ELF backend | run the produced ELF in WSL Ubuntu (available), same differential programs | todo |
| 4 | Heap + dynamic text/vectors | needs an ownership design decision first | design only |
| 5 | Release tier | needs a dependency decision (LLVM/Cranelift vs own optimizer) | decision |

## Decisions already made (mine, reversible)
- Structs are lowered to scalar locals and out-buffers before codegen. Backends, `Session`
  and any new backend never see a struct. The interpreter oracle keeps native struct
  semantics, so the lowering is tested against an independent model.
- Dotted paths (`p.a.x`) are one identifier token. No new node kind for field read/assign.
- Phase 4 and 5 are not started without the user: heap = ownership model is contested
  architecture; Cranelift/LLVM breaks the zero-dependency rule.

## Acceptance for the whole roadmap
- Existing tests, fmt, clippy `-D warnings` stay green after every phase; files stay < 800 lines.
- Each phase ends with a commit on the feature branch and a mutation check of the new logic.
