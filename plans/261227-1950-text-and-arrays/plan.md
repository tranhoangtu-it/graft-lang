# Milestone 2a: text, fixed arrays, borrowed slices

Status: backend, oracle and docs done; see the design doc for the summary (branch `feat/structs-and-text`).

## Why not structs first
Structs need project-level type declarations. `Session` slots, `patch` and the IDE all
assume every top-level item is a function, so structs are a separate refactor (2b).
Text and arrays need no declarations and unlock real programs now.

## Memory model (decision, safe by construction)
- Every value lives in a stack frame or in read-only data. No heap, no pointers in the language.
- `text`: immutable, string literal only (for now). Object = `{len: i64, bytes}` in `.rdata`.
- `[T; N]` (T = i64 | bool, 1 <= N <= 4096): local only, not copyable, not returnable.
  Object in frame = `{len: i64, elems: 8 bytes each}`.
- Borrow: `&[T]` / `&mut [T]` only as parameter types; call site writes `f(&a)` / `f(&mut a)`.
  A borrow cannot be stored, returned or nested, so it can never dangle. Same variable borrowed
  twice with one `&mut` is refused.
- Indexing is bounds-checked; out of range traps with exit code 101 (same as division by zero).
- Builtins: `print_text(text) uses io`, `len(array | slice | text) -> i64`, `byte_at(text, i64) -> i64`.

## Phases
1. Syntax: lexer (`[ ] &` and string tokens), ast kinds, parser, canonical printer, round-trip tests.
2. Checker: new types, borrow rules, new error codes, diagnostics tests.
3. Backend: `.rdata` section, index/bounds check encodings, frame probe, `print_text` stub.
4. Oracle: reference interpreter + random programs with arrays/text/OOB; differential test.
5. Session/IDE: confirm incremental path, highlight strings, docs.

## Acceptance
- All existing tests still pass; fmt and clippy clean.
- New e2e programs (sieve, bubble sort, text output, OOB trap) match the interpreter byte for byte.
- 1500-case serve property run still shows no divergence.

## Out of scope (2b)
structs, nested arrays, slices of text, text concatenation/heap, array copy.
